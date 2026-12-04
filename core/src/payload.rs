#[cfg(target_has_atomic = "ptr")]
use alloc::{borrow::Cow, string::String, sync::Arc, vec::Vec};

/// An encoded interaction payload plus protocol-neutral media metadata.
///
/// `body` is stored as `Arc<[u8]>` rather than `Vec<u8>` so cloning a `Payload`
/// is a single refcount bump while retained results share their backing. Access the bytes
/// via `body.as_ref()` / `&body[..]` (the `as_slice` method is unstable on
/// `Arc<[u8]>`).
#[cfg(target_has_atomic = "ptr")]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Payload {
    /// Encoded payload bytes (shared by reference).
    pub body: Arc<[u8]>,
    /// Media type for the encoded payload.
    pub content_type: String,
    /// Optional content coding such as gzip.
    pub content_coding: Option<String>,
}

#[cfg(target_has_atomic = "ptr")]
impl Payload {
    /// Retained backing for this shape, including the shared body allocation
    /// and the capacities of owned media metadata.
    pub fn backing_bytes(body: usize, media: usize, coding: usize) -> Option<usize> {
        use core::{alloc::Layout, mem::size_of};
        let body = Layout::new::<[usize; 2]>()
            .extend(Layout::array::<u8>(body).ok()?)
            .ok()?
            .0
            .pad_to_align();
        size_of::<Self>()
            .checked_add(body.size())?
            .checked_add(media)?
            .checked_add(coding)
    }

    /// Borrows bytes and media metadata without lending their allocation owners.
    pub fn view(&self) -> PayloadView<'_> {
        PayloadView {
            body: &self.body,
            content_type: &self.content_type,
            content_coding: self.content_coding.as_deref(),
        }
    }

    /// Creates a payload with explicit media metadata.
    pub fn new(body: impl Into<Arc<[u8]>>, content_type: impl Into<String>) -> Self {
        Self {
            body: body.into(),
            content_type: content_type.into(),
            content_coding: None,
        }
    }

    /// Adds content coding metadata.
    pub fn with_content_coding(mut self, content_coding: impl Into<String>) -> Self {
        self.content_coding = Some(content_coding.into());
        self
    }
}

/// Read-only payload slices tied to the owner lending them. Cloning this view
/// cannot retain the original allocation beyond that owner's lifetime. Retain
/// the original owner and its loan while using funded bytes; explicit byte
/// copies belong to the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PayloadView<'a> {
    /// Original encoded bytes.
    pub body: &'a [u8],
    /// Original media type.
    pub content_type: &'a str,
    /// Original content coding, when present.
    pub content_coding: Option<&'a str>,
}

/// Unencoded application data passed to a payload codec.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodecInput<'a> {
    /// Application-level bytes to encode.
    pub body: &'a [u8],
}

/// Protocol-neutral payload codec contract.
#[cfg(target_has_atomic = "ptr")]
pub trait PayloadCodec {
    /// Returns the media type handled by this codec.
    fn content_type(&self) -> Cow<'_, str>;

    /// Encodes application bytes into a payload.
    fn encode(&self, input: CodecInput<'_>) -> crate::CoreResult<Payload>;

    /// Decodes a payload into application bytes.
    fn decode(&self, payload: &Payload) -> crate::CoreResult<Vec<u8>>;

    /// Returns the application bytes without normalizing, when the codec
    /// supports it.
    ///
    /// The default implementation falls back to [`decode`](Self::decode)
    /// (normalized, owned). Codecs that can hand back the original wire bytes
    /// without re-encoding override this to return [`Cow::Borrowed`], letting
    /// handlers parse the value directly and avoid a normalize-then-reparse
    /// round-trip on the hot path. Use [`decode`](Self::decode) instead when
    /// the bytes must be byte-stable for signing or hashing.
    fn decode_raw<'a>(&self, payload: &'a Payload) -> crate::CoreResult<Cow<'a, [u8]>> {
        self.decode(payload).map(Cow::Owned)
    }
}
