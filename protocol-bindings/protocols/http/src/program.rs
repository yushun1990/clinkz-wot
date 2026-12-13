//! HTTP vocabulary/default interpretation belongs with the HTTP executor.
use super::*;
use std::borrow::Cow;

pub(super) const COMPATIBILITY: BindingArtifactCompatibility =
    BindingArtifactCompatibility::new(*b"clinkz-http-v007");

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Span {
    name: (u16, u16),
    value: (u16, u16),
}
/// Endpoint-specialized program for the caller-driven finite client.
#[derive(Clone, Copy, Debug)]
pub(super) struct HttpArtifact {
    pub(super) instructions: HttpInstructions,
    pub(super) target: [u8; 256],
    pub(super) target_len: u16,
}
impl HttpArtifact {
    #[cfg(any(feature = "prepare", test))]
    pub(super) fn at(target: &str, instructions: HttpInstructions) -> Self {
        let mut program = Self {
            instructions,
            target: [0; 256],
            target_len: 0,
        };
        program.set_target(target);
        program
    }

    pub(super) fn set_target(&mut self, target: &str) {
        self.target[..target.len()].copy_from_slice(target.as_bytes());
        self.target_len = target.len() as u16;
    }

    pub(super) fn target(&self) -> &str {
        std::str::from_utf8(&self.target[..self.target_len as usize]).unwrap()
    }
}

/// Source-free native instructions shared by the two HTTP clients.
#[derive(Clone, Copy, Debug)]
pub(super) struct HttpInstructions {
    pub(super) operation: Operation,
    pub(super) responses: crate::responses::HttpResponses,
    pub(super) secure: bool,
    pub(super) authentication: crate::security::HttpSecurity,
    pub(super) method: &'static str,
    pub(super) headers: [Span; 8],
    pub(super) count: u8,
    pub(super) bytes: [u8; 1024],
    // Retain one native layout with and without the preparation facet.
    #[allow(dead_code)]
    pub(super) used: u16,
}
impl Default for HttpInstructions {
    fn default() -> Self {
        Self {
            operation: Operation::ReadProperty,
            responses: crate::responses::HttpResponses::default(),
            secure: false,
            authentication: crate::security::HttpSecurity::default(),
            method: "GET",
            headers: [Span::default(); 8],
            count: 0,
            bytes: [0; 1024],
            used: 0,
        }
    }
}
impl HttpInstructions {
    pub(super) fn method(&self) -> &'static str {
        self.method
    }
    pub(super) fn headers(&self) -> impl Iterator<Item = (&str, &str)> {
        self.headers[..self.count as usize].iter().map(|s| {
            let text = |(start, end)| {
                std::str::from_utf8(&self.bytes[start as usize..end as usize]).unwrap()
            };
            (text(s.name), text(s.value))
        })
    }
    #[cfg(feature = "prepare")]
    pub(super) fn header(&mut self, name: &str, value: &str) -> CoreResult<()> {
        if self.count == 8
            || self.used as usize + name.len() + value.len() > self.bytes.len()
            || hyper::header::HeaderName::from_bytes(name.as_bytes()).is_err()
            || hyper::header::HeaderValue::from_str(value).is_err()
            || [
                "host",
                "connection",
                "content-length",
                "transfer-encoding",
                "content-encoding",
                "trailer",
                "te",
                "upgrade",
                "authorization",
                "x-api-key",
                "proxy-authorization",
                "cookie",
            ]
            .iter()
            .any(|h| name.eq_ignore_ascii_case(h))
            || (name.eq_ignore_ascii_case("accept")
                && (value != "application/json"
                    || self
                        .headers()
                        .any(|(n, _)| n.eq_ignore_ascii_case("accept"))))
            || (name.eq_ignore_ascii_case("content-type")
                && (value != "application/json"
                    || self
                        .headers()
                        .any(|(n, _)| n.eq_ignore_ascii_case("content-type"))))
        {
            return Err(super::compiler::unsupported());
        }
        let start = self.used as usize;
        self.bytes[start..start + name.len()].copy_from_slice(name.as_bytes());
        let middle = start + name.len();
        self.bytes[middle..middle + value.len()].copy_from_slice(value.as_bytes());
        self.used = (middle + value.len()) as u16;
        self.headers[self.count as usize] = Span {
            name: (start as u16, middle as u16),
            value: (middle as u16, self.used),
        };
        self.count += 1;
        Ok(())
    }
}

/// All normalized inputs to Consumer instruction lowering.
/// Fresh compilation and reuse use this same type and derived equality. Lowering
/// cannot inspect a TD, endpoint, registration or another dependency inventory.
/// A new TD-dependent instruction needs a field here: equality includes it, and
/// both exhaustive constructors must supply it. Owned descendants also need
/// their usual explicit storage/work accounting.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct HttpRequestInput<'a> {
    pub(super) operation: Operation,
    pub(super) secure: bool,
    pub(super) authentication: crate::security::HttpSecurity,
    pub(super) method: &'static str,
    pub(super) headers: Vec<(Cow<'a, str>, Cow<'a, str>)>,
    pub(super) responses: Vec<crate::responses::HttpResponseInput>,
}

#[cfg(feature = "prepare")]
impl HttpRequestInput<'_> {
    pub(super) fn lower(&self) -> CoreResult<HttpInstructions> {
        let mut output = HttpInstructions {
            operation: self.operation,
            secure: self.secure,
            authentication: self.authentication,
            method: self.method,
            responses: crate::responses::HttpResponses::lower(&self.responses),
            ..HttpInstructions::default()
        };
        for (name, value) in &self.headers {
            output.header(name, value)?;
        }
        Ok(output)
    }

    /// Exact requested descendants for the owned representation. Borrowed
    /// extraction allocates only the bounded coordinate vectors, not strings.
    pub(super) fn owned_bytes(&self) -> usize {
        self.headers.capacity() * std::mem::size_of::<(Cow<'static, str>, Cow<'static, str>)>()
            + self
                .headers
                .iter()
                .flat_map(|(n, v)| [n, v])
                .map(|s| match s {
                    Cow::Borrowed(s) => s.len(),
                    Cow::Owned(s) => s.capacity(),
                })
                .sum::<usize>()
            + self.responses.capacity() * std::mem::size_of::<crate::responses::HttpResponseInput>()
    }

    pub(super) fn into_owned(self) -> HttpRequestInput<'static> {
        HttpRequestInput {
            operation: self.operation,
            secure: self.secure,
            authentication: self.authentication,
            method: self.method,
            headers: self
                .headers
                .into_iter()
                .map(|(n, v)| (Cow::Owned(n.into_owned()), Cow::Owned(v.into_owned())))
                .collect(),
            responses: self.responses,
        }
    }
}
