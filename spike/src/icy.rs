//! ICY (Shoutcast/Icecast) stream splitter.
//!
//! Internet radio servers often interleave text metadata blocks into the audio
//! byte stream. When the client sends `Icy-MetaData: 1`, the server responds with
//! an `ICY-Meta-Interval: N` header: after every N bytes of audio there is a
//! 1-byte length prefix followed by that many **16-byte blocks** of metadata
//! text, e.g. `StreamTitle='Artist - Song';StreamUrl='';` null-padded to a
//! multiple of 16. (The length byte counts 16-byte units, not bytes — a
//! well-documented ICY quirk; verified 2026-12-16 against walmradio.com and
//! KEXP streams.)
//!
//! [`IcySplitter`] separates the two streams; [`parse_stream_title`] extracts the
//! title from a metadata block.

/// Splits an ICY-interleaved byte stream into audio runs and metadata strings.
pub struct IcySplitter {
    metaint: Option<usize>,
    state: State,
    pending: Vec<u8>,
    offset: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    /// No metadata interleaved: everything is audio.
    Passthrough,
    /// Collecting audio until `metaint` bytes have been emitted.
    Audio { remaining: usize },
    /// Reading the 1-byte metadata length prefix.
    MetaLen,
    /// Reading `remaining` bytes of metadata text.
    Meta { remaining: usize },
}

impl IcySplitter {
    /// Create a splitter. `metaint` is the value of the `ICY-Meta-Interval`
    /// response header (0 or absent disables metadata interleaving).
    pub fn new(metaint: Option<usize>) -> Self {
        let metaint = metaint.filter(|&n| n > 0);
        let state = match metaint {
            Some(n) => State::Audio { remaining: n },
            None => State::Passthrough,
        };
        Self { metaint, state, pending: Vec::new(), offset: 0 }
    }

    /// Feed raw stream bytes. Calls `on_audio` for each run of audio bytes and
    /// `on_meta` for each complete metadata block (raw, unparsed).
    ///
    /// Chunk boundaries are arbitrary: feed as little or as much as you like.
    pub fn feed(&mut self, data: &[u8], on_audio: &mut impl FnMut(&[u8]), on_meta: &mut impl FnMut(&str)) {
        if self.metaint.is_none() {
            on_audio(data);
            return;
        }

        // Compact the pending buffer when most of it has been consumed.
        if self.offset > 0 && (self.offset == self.pending.len() || self.offset * 2 >= self.pending.len()) {
            self.pending.drain(..self.offset);
            self.offset = 0;
        }
        self.pending.extend_from_slice(data);

        let metaint = self.metaint.unwrap();
        loop {
            match self.state {
                State::Audio { remaining } => {
                    let avail = self.pending.len() - self.offset;
                    let take = remaining.min(avail);
                    if take > 0 {
                        on_audio(&self.pending[self.offset..self.offset + take]);
                        self.offset += take;
                    }
                    if remaining == take {
                        self.state = State::MetaLen;
                    } else {
                        self.state = State::Audio { remaining: remaining - take };
                        break;
                    }
                }
                State::MetaLen => {
                    if self.offset >= self.pending.len() {
                        break;
                    }
                    let len = self.pending[self.offset] as usize;
                    self.offset += 1;
                    if len == 0 {
                        // Zero-length block: padding, no metadata. Back to audio.
                        self.state = State::Audio { remaining: metaint };
                    } else {
                        // The length byte counts 16-byte blocks (ICY protocol).
                        self.state = State::Meta { remaining: len * 16 };
                    }
                }
                State::Meta { remaining } => {
                    let avail = self.pending.len() - self.offset;
                    if avail < remaining {
                        break;
                    }
                    let raw = &self.pending[self.offset..self.offset + remaining];
                    self.offset += remaining;
                    // Strip null padding before handing the block out.
                    let end = raw.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
                    let text = String::from_utf8_lossy(&raw[..end]).into_owned();
                    on_meta(&text);
                    self.state = State::Audio { remaining: metaint };
                }
                State::Passthrough => unreachable!(),
            }
        }
    }
}

/// Extract the `StreamTitle` value from a raw ICY metadata block such as
/// `StreamTitle='Artist - Song';StreamUrl='';`.
///
/// Returns `None` when the key is absent or the title is empty.
pub fn parse_stream_title(meta: &str) -> Option<String> {
    const KEY: &str = "StreamTitle=";
    let start = meta.find(KEY)? + KEY.len();
    let rest = &meta[start..];

    let value = if let Some(quoted) = rest.strip_prefix('\'') {
        // Quoted value: scan for the closing quote. A quote only closes the
        // value when followed by ';' or end-of-string, and when not escaped.
        // (Some servers send unescaped apostrophes inside titles, e.g.
        // `StreamTitle='Don't Stop';` — naive scanning would truncate there.)
        let bytes = quoted.as_bytes();
        let mut end = None;
        for (idx, &b) in bytes.iter().enumerate() {
            if b != b'\'' || (idx > 0 && bytes[idx - 1] == b'\\') {
                continue;
            }
            if idx + 1 == bytes.len() || bytes[idx + 1] == b';' {
                end = Some(idx);
                break;
            }
        }
        match end {
            Some(e) => &quoted[..e],
            None => quoted, // malformed block: take the rest
        }
    } else {
        // Unquoted (non-standard): value ends at the first ';'.
        rest.split(';').next().unwrap_or(rest)
    };

    let unescaped = value.replace("\\'", "'");
    let v = unescaped.trim();
    if v.is_empty() {
        None
    } else {
        Some(v.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passthrough_without_metaint() {
        let mut s = IcySplitter::new(None);
        let mut audio = Vec::new();
        s.feed(b"hello", &mut |a| audio.extend_from_slice(a), &mut |_| panic!("no meta expected"));
        assert_eq!(audio, b"hello");
    }

    #[test]
    fn splits_audio_and_metadata() {
        // metaint=16: 16 audio bytes, 1 len byte (=1 → 16-byte block), repeat.
        let mut s = IcySplitter::new(Some(16));
        let mut audio = Vec::new();
        let mut metas = Vec::new();
        let mut block1 = b"HELLO".to_vec();
        block1.resize(16, 0);
        let mut block2 = b"WORLD!".to_vec();
        block2.resize(16, 0);
        let mut payload = vec![b'A'; 16];
        payload.push(1);
        payload.extend_from_slice(&block1);
        payload.extend_from_slice(&vec![b'B'; 16]);
        payload.push(1);
        payload.extend_from_slice(&block2);
        s.feed(&payload, &mut |a| audio.extend_from_slice(a), &mut |m| metas.push(m.to_string()));
        let mut want = vec![b'A'; 16];
        want.extend_from_slice(&vec![b'B'; 16]);
        assert_eq!(audio, want);
        assert_eq!(metas, vec!["HELLO".to_string(), "WORLD!".to_string()]);
    }

    #[test]
    fn handles_fragmented_feeds() {
        // Feed one byte at a time across metadata boundaries.
        let mut s = IcySplitter::new(Some(3));
        let mut audio = Vec::new();
        let mut metas = Vec::new();
        let mut meta1 = b"ABCD".to_vec();
        meta1.resize(16, 0);
        let mut meta2 = b"EF".to_vec();
        meta2.resize(16, 0);
        let mut payload = b"AAA".to_vec();
        payload.push(1);
        payload.extend_from_slice(&meta1);
        payload.extend_from_slice(b"CDD");
        payload.push(1);
        payload.extend_from_slice(&meta2);
        payload.extend_from_slice(b"GG"); // trailing partial audio
        for b in &payload {
            s.feed(std::slice::from_ref(b), &mut |a| audio.extend_from_slice(a), &mut |m| metas.push(m.to_string()));
        }
        assert_eq!(audio, b"AAACDDGG"); // trailing audio bytes are emitted immediately
        assert_eq!(metas, vec!["ABCD".to_string(), "EF".to_string()]);
    }

    #[test]
    fn null_padding_is_stripped_from_block() {
        // Real-world shape: `StreamTitle='X';` null-padded to a 16-byte unit.
        let mut s = IcySplitter::new(Some(8));
        let mut audio = Vec::new();
        let mut metas = Vec::new();
        let mut meta = b"StreamTitle='X';".to_vec();
        meta.resize(16, 0);
        let mut payload = b"AAAAAAAA".to_vec();
        payload.push(1);
        payload.extend_from_slice(&meta);
        payload.extend_from_slice(b"BBBBBBBB");
        s.feed(&payload, &mut |a| audio.extend_from_slice(a), &mut |m| metas.push(m.to_string()));
        assert_eq!(audio, b"AAAAAAAABBBBBBBB");
        assert_eq!(metas, vec!["StreamTitle='X';".to_string()]);
        assert_eq!(parse_stream_title(&metas[0]).as_deref(), Some("X"));
    }

    #[test]
    fn zero_length_meta_is_skipped() {
        let mut s = IcySplitter::new(Some(2));
        let mut audio = Vec::new();
        let mut metas = Vec::new();
        s.feed(b"AA\x00BB", &mut |a| audio.extend_from_slice(a), &mut |m| metas.push(m.to_string()));
        assert_eq!(audio, b"AABB");
        assert!(metas.is_empty());
    }

    #[test]
    fn parse_titles() {
        assert_eq!(parse_stream_title("StreamTitle='Artist - Song';StreamUrl='';").as_deref(), Some("Artist - Song"));
        assert_eq!(parse_stream_title("StreamTitle='';").as_deref(), None);
        assert_eq!(parse_stream_title("StreamUrl='';StreamTitle='X';").as_deref(), Some("X"));
        assert_eq!(parse_stream_title("StreamTitle=NoQuotes;").as_deref(), Some("NoQuotes"));
        assert_eq!(parse_stream_title("StreamTitle='It\\'s Here';").as_deref(), Some("It's Here"));
        // Real-world (walmradio): unescaped apostrophe inside the title.
        assert_eq!(
            parse_stream_title("StreamTitle='The Day Isn't Long by Frankie Laine';StreamUrl='';").as_deref(),
            Some("The Day Isn't Long by Frankie Laine")
        );
        // No closing quote at all: fall back to the rest of the block.
        assert_eq!(parse_stream_title("StreamTitle='unterminated").as_deref(), Some("unterminated"));
        assert_eq!(parse_stream_title("no title here"), None);
    }
}
