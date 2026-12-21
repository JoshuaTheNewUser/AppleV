
// Bounded primitives for reading KineMaster project containers.
//
// The container markers and the length-delimited wire fields documented
// here are based on independently observed project-file samples. This
// module deliberately does not assign meanings to undocumented numeric
// fields or claim that the entire file is a Protocol Buffers message.
//
// The first implementation exposes the container sections and a
// protobuf-compatible wire reader for the timeline payload. Mapping those
// records into crate::Project is a separate, incremental step.

use std::fmt;

/// Maximum size of one length-delimited field accepted by the reader.
pub const MAX_FIELD_BYTES: usize = 64 * 1024 * 1024;

const HEADER_MARKER: &[u8; 4] = b"KHDR";
const TIMELINE_MARKER: &[u8; 4] = b"TLIN";
const FOOTER_MARKER: &[u8; 4] = b"FTRX";

/// A bounded view of the three recognizable sections of a project file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProjectSections<'a> {
    /// Bytes before the timeline marker, including the header marker.
    pub header: &'a [u8],
    /// Bytes after TLIN and before FTRX.
    pub timeline: &'a [u8],
    /// Bytes from the footer marker to the end of the file.
    pub footer: &'a [u8],
}

impl<'a> ProjectSections<'a> {
    /// Locate the KHDR, TLIN and FTRX markers in a project file.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, DecodeError> {
        let header = find_marker(bytes, HEADER_MARKER)
            .ok_or_else(|| DecodeError::new(0, DecodeErrorKind::MissingHeader))?;
        let timeline = find_marker(bytes, TIMELINE_MARKER)
            .ok_or_else(|| DecodeError::new(0, DecodeErrorKind::MissingTimeline))?;
        let footer = find_marker(bytes, FOOTER_MARKER)
            .ok_or_else(|| DecodeError::new(0, DecodeErrorKind::MissingFooter))?;

        if header >= timeline
            || timeline.checked_add(4).map_or(true, |end| end > footer)
        {
            return Err(DecodeError::new(
                timeline,
                DecodeErrorKind::InvalidSectionOrder,
            ));
        }

        if footer.checked_add(4).map_or(true, |end| end > bytes.len()) {
            return Err(DecodeError::new(
                footer,
                DecodeErrorKind::TruncatedField,
            ));
        }

        Ok(Self {
            header: &bytes[..timeline],
            timeline: &bytes[timeline + 4..footer],
            footer: &bytes[footer..],
        })
    }

    /// Read the timeline as protobuf-compatible wire fields.
    pub fn timeline_fields(&self) -> MessageReader<'a> {
        MessageReader::new(self.timeline)
    }
}

fn find_marker(bytes: &[u8], marker: &[u8; 4]) -> Option<usize> {
    bytes.windows(marker.len()).position(|window| window == marker)
}

/// The wire representation of a supported field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldValue<'a> {
    /// Unsigned base-128 integer.
    Varint(u64),
    /// Eight bytes, little-endian.
    Fixed64([u8; 8]),
    /// A borrowed length-delimited payload.
    Bytes(&'a [u8]),
    /// Four bytes, little-endian.
    Fixed32([u8; 4]),
}

/// One decoded field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field<'a> {
    /// Protobuf field number.
    pub number: u32,
    /// Decoded wire value.
    pub value: FieldValue<'a>,
    /// Byte offset of the field key.
    pub offset: usize,
}

/// Why a project-file record could not be decoded safely.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeErrorKind {
    TruncatedVarint,
    VarintOverflow,
    InvalidFieldKey,
    UnsupportedWireType(u8),
    TruncatedField,
    InvalidLength,
    MissingHeader,
    MissingTimeline,
    MissingFooter,
    InvalidSectionOrder,
}

/// A decoding error with its byte offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeError {
    pub offset: usize,
    pub kind: DecodeErrorKind,
}

impl DecodeError {
    fn new(offset: usize, kind: DecodeErrorKind) -> Self {
        Self { offset, kind }
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "KineMaster project decode error at byte {}: {:?}",
            self.offset, self.kind
        )
    }
}

impl std::error::Error for DecodeError {}

/// A sequential, allocation-free reader for protobuf-compatible wire fields.
#[derive(Clone, Debug)]
pub struct MessageReader<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> MessageReader<'a> {
    /// Start reading a message from its first byte.
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, position: 0 }
    }

    /// Number of bytes already consumed.
    pub const fn position(&self) -> usize {
        self.position
    }

    /// Decode the next field, returning None at the exact end.
    pub fn next_field(&mut self) -> Result<Option<Field<'a>>, DecodeError> {
        if self.position == self.bytes.len() {
            return Ok(None);
        }

        let offset = self.position;
        let key = read_varint(self.bytes, &mut self.position)?;

        if key == 0 || key >> 3 > 0x1fff_ffff {
            return Err(DecodeError::new(offset, DecodeErrorKind::InvalidFieldKey));
        }

        let number = (key >> 3) as u32;
        let wire_type = (key & 7) as u8;

        let value = match wire_type {
            0 => FieldValue::Varint(read_varint(self.bytes, &mut self.position)?),
            1 => FieldValue::Fixed64(self.read_array::<8>()?),
            2 => {
                let length = read_varint(self.bytes, &mut self.position)?;
                let length = usize::try_from(length)
                    .map_err(|_| DecodeError::new(offset, DecodeErrorKind::InvalidLength))?;

                if length > MAX_FIELD_BYTES {
                    return Err(DecodeError::new(offset, DecodeErrorKind::InvalidLength));
                }

                let end = self.position.checked_add(length)
                    .ok_or_else(|| DecodeError::new(offset, DecodeErrorKind::InvalidLength))?;

                let payload = self.bytes.get(self.position..end)
                    .ok_or_else(|| DecodeError::new(offset, DecodeErrorKind::TruncatedField))?;

                self.position = end;
                FieldValue::Bytes(payload)
            }
            5 => FieldValue::Fixed32(self.read_array::<4>()?),
            other => {
                return Err(DecodeError::new(
                    offset,
                    DecodeErrorKind::UnsupportedWireType(other),
                ));
            }
        };

        Ok(Some(Field { number, value, offset }))
    }

    fn read_array<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        let start = self.position;
        let end = start.checked_add(N)
            .ok_or_else(|| DecodeError::new(start, DecodeErrorKind::TruncatedField))?;

        let bytes = self.bytes.get(start..end)
            .ok_or_else(|| DecodeError::new(start, DecodeErrorKind::TruncatedField))?;

        let mut result = [0; N];
        result.copy_from_slice(bytes);
        self.position = end;

        Ok(result)
    }
}

fn read_varint(bytes: &[u8], position: &mut usize) -> Result<u64, DecodeError> {
    let start = *position;
    let mut value = 0_u64;

    for index in 0..10 {
        let byte = *bytes.get(*position)
            .ok_or_else(|| DecodeError::new(start, DecodeErrorKind::TruncatedVarint))?;

        *position += 1;

        if index == 9 && byte > 1 {
            return Err(DecodeError::new(start, DecodeErrorKind::VarintOverflow));
        }

        value |= u64::from(byte & 0x7f) << (index * 7);

        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }

    Err(DecodeError::new(start, DecodeErrorKind::VarintOverflow))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_observed_field_keys_and_uri_length() {
        // 82 07 = field 112, wire type 2; 22 = 34 bytes.
        let uri = b"kmm://path-rel/contents%2F1009.m4a";
        assert_eq!(uri.len(), 34);

        let mut bytes = vec![0x82, 0x07, 0x22];
        bytes.extend_from_slice(uri);

        let mut reader = MessageReader::new(&bytes);
        let field = reader.next_field().expect("valid field").expect("one field");

        assert_eq!(field.number, 112);
        assert_eq!(field.value, FieldValue::Bytes(uri));
        assert!(reader.next_field().expect("end").is_none());
    }

    #[test]
    fn reads_varints_and_fixed_width_values() {
        let mut reader = MessageReader::new(&[
            0x08, 0x96, 0x01,
            0x15, 0x00, 0x00, 0x80, 0x3f,
        ]);

        assert_eq!(
            reader.next_field().expect("varint").expect("field").value,
            FieldValue::Varint(150)
        );

        assert_eq!(
            reader.next_field().expect("fixed32").expect("field").value,
            FieldValue::Fixed32([0, 0, 0x80, 0x3f])
        );

        assert!(reader.next_field().expect("end").is_none());
    }

    #[test]
    fn rejects_truncated_length_delimited_field() {
        let mut reader = MessageReader::new(&[0x12, 0x05, b'a', b'b']);
        let error = reader.next_field().expect_err("truncated payload");

        assert_eq!(error.kind, DecodeErrorKind::TruncatedField);
    }

    #[test]
    fn rejects_overflowing_varint() {
        let mut reader = MessageReader::new(&[
            0x08, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xff, 0xff, 0xff, 0x02,
        ]);

        let error = reader.next_field().expect_err("overflowing varint");

        assert_eq!(error.kind, DecodeErrorKind::VarintOverflow);
    }

    #[test]
    fn locates_container_sections() {
        let bytes = b"prefixKHDRheaderTLINtimelineFTRX";
        let sections = ProjectSections::parse(bytes).expect("valid markers");

        assert_eq!(sections.header, b"prefixKHDRheader");
        assert_eq!(sections.timeline, b"timeline");
        assert_eq!(sections.footer, b"FTRX");
    }

    #[test]
    fn rejects_missing_or_reordered_markers() {
        assert_eq!(
            ProjectSections::parse(b"KHDRtimelineFTRX")
                .expect_err("missing TLIN").kind,
            DecodeErrorKind::MissingTimeline
        );

        assert_eq!(
            ProjectSections::parse(b"TLINKHDRFTRX")
                .expect_err("wrong order").kind,
            DecodeErrorKind::InvalidSectionOrder
        );
    }
}
