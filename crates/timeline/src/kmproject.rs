
use std::fmt;

/// Public format reference:
/// https://lev.cx/2026/09/20/kinemaster-file-format

const MAGIC: &[u8; 4] = &[0xF3, 0x4B, 0x4D, 0xEA];
const HEADER: &[u8; 4] = b"KHDR";
const TIMELINE: &[u8; 4] = b"TLIN";
const FOOTER: &[u8; 4] = b"FTRX";

pub const MAX_CHUNK_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_CHUNKS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chunk<'a> {
    pub tag: [u8; 4],
    pub payload: &'a [u8],
    pub offset: usize,
}

impl Chunk<'_> {
    pub fn is(&self, tag: &[u8; 4]) -> bool {
        &self.tag == tag
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KineProject<'a> {
    pub version: u32,
    pub chunks: Vec<Chunk<'a>>,
}

impl<'a> KineProject<'a> {
    /// Parses the chunked .kmproject container.
    ///
    /// Layout:
    /// magic, big-endian version, then tag + big-endian length + payload.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, DecodeError> {
        if bytes.len() < 8 {
            return Err(DecodeError::new(0, DecodeErrorKind::TruncatedHeader));
        }

        if bytes.get(..4) != Some(MAGIC.as_slice()) {
            return Err(DecodeError::new(0, DecodeErrorKind::InvalidMagic));
        }

        let version = read_u32_be(bytes, 4)?;
        if version != 1 {
            return Err(DecodeError::new(
                4,
                DecodeErrorKind::UnsupportedVersion(version),
            ));
        }

        let mut position = 8usize;
        let mut chunks = Vec::new();
        let mut found_header = false;
        let mut found_timeline = false;
        let mut found_footer = false;

        while position < bytes.len() {
            if chunks.len() >= MAX_CHUNKS {
                return Err(DecodeError::new(
                    position,
                    DecodeErrorKind::TooManyChunks,
                ));
            }

            let chunk_offset = position;
            let header_end = position.checked_add(8).ok_or_else(|| {
                DecodeError::new(position, DecodeErrorKind::InvalidLength)
            })?;

            let chunk_header = bytes.get(position..header_end).ok_or_else(|| {
                DecodeError::new(position, DecodeErrorKind::TruncatedChunkHeader)
            })?;

            let mut tag = [0u8; 4];
            tag.copy_from_slice(&chunk_header[..4]);

            let length = u32::from_be_bytes([
                chunk_header[4],
                chunk_header[5],
                chunk_header[6],
                chunk_header[7],
            ]) as usize;

            if length > MAX_CHUNK_BYTES {
                return Err(DecodeError::new(
                    chunk_offset,
                    DecodeErrorKind::ChunkTooLarge,
                ));
            }

            let payload_start = header_end;
            let payload_end = payload_start.checked_add(length).ok_or_else(|| {
                DecodeError::new(chunk_offset, DecodeErrorKind::InvalidLength)
            })?;

            let payload = bytes.get(payload_start..payload_end).ok_or_else(|| {
                DecodeError::new(payload_start, DecodeErrorKind::TruncatedChunk)
            })?;

            if &tag == HEADER {
                if found_header || found_timeline || found_footer {
                    return Err(DecodeError::new(
                        chunk_offset,
                        DecodeErrorKind::InvalidChunkOrder,
                    ));
                }
                found_header = true;
            } else if &tag == TIMELINE {
                if !found_header || found_timeline || found_footer {
                    return Err(DecodeError::new(
                        chunk_offset,
                        DecodeErrorKind::InvalidChunkOrder,
                    ));
                }
                found_timeline = true;
            } else if &tag == FOOTER {
                if !found_header || !found_timeline || found_footer || length != 0 {
                    return Err(DecodeError::new(
                        chunk_offset,
                        DecodeErrorKind::InvalidFooter,
                    ));
                }
                found_footer = true;
            }

            chunks.push(Chunk {
                tag,
                payload,
                offset: chunk_offset,
            });

            position = payload_end;

            if found_footer && position != bytes.len() {
                return Err(DecodeError::new(
                    position,
                    DecodeErrorKind::TrailingData,
                ));
            }
        }

        if !found_header {
            return Err(DecodeError::new(8, DecodeErrorKind::MissingHeader));
        }
        if !found_timeline {
            return Err(DecodeError::new(8, DecodeErrorKind::MissingTimeline));
        }
        if !found_footer {
            return Err(DecodeError::new(position, DecodeErrorKind::MissingFooter));
        }

        Ok(Self { version, chunks })
    }

    pub fn header(&self) -> Option<&'a [u8]> {
        self.chunks
            .iter()
            .find(|chunk| chunk.is(HEADER))
            .map(|chunk| chunk.payload)
    }

    pub fn timeline(&self) -> Option<&'a [u8]> {
        self.chunks
            .iter()
            .find(|chunk| chunk.is(TIMELINE))
            .map(|chunk| chunk.payload)
    }
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Result<u32, DecodeError> {
    let end = offset.checked_add(4).ok_or_else(|| {
        DecodeError::new(offset, DecodeErrorKind::TruncatedHeader)
    })?;

    let value = bytes.get(offset..end).ok_or_else(|| {
        DecodeError::new(offset, DecodeErrorKind::TruncatedHeader)
    })?;

    Ok(u32::from_be_bytes([
        value[0], value[1], value[2], value[3],
    ]))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldValue<'a> {
    Varint(u64),
    Fixed64([u8; 8]),
    Bytes(&'a [u8]),
    Fixed32([u8; 4]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field<'a> {
    pub number: u32,
    pub value: FieldValue<'a>,
    /// Exact original bytes, including key and length prefix.
    pub raw: &'a [u8],
    pub offset: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeErrorKind {
    InvalidMagic,
    TruncatedHeader,
    UnsupportedVersion(u32),
    TruncatedChunkHeader,
    TruncatedChunk,
    InvalidLength,
    ChunkTooLarge,
    TooManyChunks,
    InvalidChunkOrder,
    InvalidFooter,
    MissingHeader,
    MissingTimeline,
    MissingFooter,
    TrailingData,
    TruncatedVarint,
    VarintOverflow,
    InvalidFieldKey,
    UnsupportedWireType(u8),
}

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

#[derive(Clone, Debug)]
pub struct MessageReader<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> MessageReader<'a> {
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, position: 0 }
    }

    pub const fn position(&self) -> usize {
        self.position
    }

    pub fn next_field(&mut self) -> Result<Option<Field<'a>>, DecodeError> {
        if self.position == self.bytes.len() {
            return Ok(None);
        }

        let start = self.position;
        let key = read_varint(self.bytes, &mut self.position)?;

        let number = key >> 3;
        let wire_type = (key & 7) as u8;

        if number == 0 || number > 0x1fff_ffff {
            return Err(DecodeError::new(
                start,
                DecodeErrorKind::InvalidFieldKey,
            ));
        }

        let value = match wire_type {
            0 => FieldValue::Varint(read_varint(
                self.bytes,
                &mut self.position,
            )?),
            1 => FieldValue::Fixed64(self.read_array::<8>()?),
            2 => {
                let length = read_varint(self.bytes, &mut self.position)?;
                let length = usize::try_from(length).map_err(|_| {
                    DecodeError::new(start, DecodeErrorKind::InvalidLength)
                })?;

                if length > MAX_CHUNK_BYTES {
                    return Err(DecodeError::new(
                        start,
                        DecodeErrorKind::InvalidLength,
                    ));
                }

                let end = self.position.checked_add(length).ok_or_else(|| {
                    DecodeError::new(start, DecodeErrorKind::InvalidLength)
                })?;

                let payload = self.bytes.get(self.position..end).ok_or_else(|| {
                    DecodeError::new(
                        self.position,
                        DecodeErrorKind::TruncatedChunk,
                    )
                })?;

                self.position = end;
                FieldValue::Bytes(payload)
            }
            5 => FieldValue::Fixed32(self.read_array::<4>()?),
            other => {
                return Err(DecodeError::new(
                    start,
                    DecodeErrorKind::UnsupportedWireType(other),
                ));
            }
        };

        Ok(Some(Field {
            number: number as u32,
            value,
            raw: &self.bytes[start..self.position],
            offset: start,
        }))
    }

    fn read_array<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        let start = self.position;
        let end = start.checked_add(N).ok_or_else(|| {
            DecodeError::new(start, DecodeErrorKind::TruncatedChunk)
        })?;

        let source = self.bytes.get(start..end).ok_or_else(|| {
            DecodeError::new(start, DecodeErrorKind::TruncatedChunk)
        })?;

        let mut result = [0; N];
        result.copy_from_slice(source);
        self.position = end;
        Ok(result)
    }
}

fn read_varint(bytes: &[u8], position: &mut usize) -> Result<u64, DecodeError> {
    let start = *position;
    let mut value = 0u64;

    for index in 0..10 {
        let byte = *bytes.get(*position).ok_or_else(|| {
            DecodeError::new(start, DecodeErrorKind::TruncatedVarint)
        })?;

        *position += 1;

        if index == 9 && byte > 1 {
            return Err(DecodeError::new(
                start,
                DecodeErrorKind::VarintOverflow,
            ));
        }

        value |= u64::from(byte & 0x7f) << (index * 7);

        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }

    Err(DecodeError::new(
        start,
        DecodeErrorKind::VarintOverflow,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_container() -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&1u32.to_be_bytes());

        bytes.extend_from_slice(b"KHDR");
        bytes.extend_from_slice(&2u32.to_be_bytes());
        bytes.extend_from_slice(&[0x08, 0x01]);

        bytes.extend_from_slice(b"TLIN");
        bytes.extend_from_slice(&2u32.to_be_bytes());
        bytes.extend_from_slice(&[0x10, 0x02]);

        bytes.extend_from_slice(b"FTRX");
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes
    }

    #[test]
    fn parses_documented_container() {
        let bytes = sample_container();
        let project = KineProject::parse(&bytes).expect("valid project");

        assert_eq!(project.version, 1);
        assert_eq!(project.header(), Some(&[0x08, 0x01][..]));
        assert_eq!(project.timeline(), Some(&[0x10, 0x02][..]));
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = sample_container();
        bytes[0] = 0;

        assert_eq!(
            KineProject::parse(&bytes).expect_err("bad magic").kind,
            DecodeErrorKind::InvalidMagic
        );
    }

    #[test]
    fn rejects_truncated_chunk() {
        let mut bytes = sample_container();
        bytes.truncate(bytes.len() - 3);

        assert!(KineProject::parse(&bytes).is_err());
    }

    #[test]
    fn rejects_nonempty_footer() {
        let mut bytes = sample_container();
        let footer_length_offset = bytes.len() - 4;
        bytes[footer_length_offset..].copy_from_slice(&1u32.to_be_bytes());

        assert_eq!(
            KineProject::parse(&bytes).expect_err("invalid footer").kind,
            DecodeErrorKind::InvalidFooter
        );
    }

    #[test]
    fn protobuf_reader_preserves_raw_fields() {
        let bytes = [0x08, 0x96, 0x01];
        let mut reader = MessageReader::new(&bytes);
        let field = reader.next_field().expect("valid").expect("field");

        assert_eq!(field.number, 1);
        assert_eq!(field.value, FieldValue::Varint(150));
        assert_eq!(field.raw, &bytes);
    }

    #[test]
    fn rejects_truncated_protobuf_field() {
        let mut reader = MessageReader::new(&[0x12, 0x05, b'a', b'b']);
        assert!(reader.next_field().is_err());
    }
}
