use encoding_rs::WINDOWS_1252;
use serde::Serialize;
use std::{io, path::Path};

const HEADER_SIZE: usize = 10;
const RADIX: u32 = 253;
const MAX_COUNT: usize = (RADIX * RADIX - 1) as usize;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Items,
    Npcs,
    Spells,
    Classes,
}

impl Kind {
    pub const ALL: [Self; 4] = [Self::Items, Self::Npcs, Self::Spells, Self::Classes];

    pub fn file(self) -> &'static str {
        match self {
            Self::Items => "dat001.eif",
            Self::Npcs => "dtn001.enf",
            Self::Spells => "dsl001.esf",
            Self::Classes => "dat001.ecf",
        }
    }

    fn signature(self) -> &'static [u8; 3] {
        match self {
            Self::Items => b"EIF",
            Self::Npcs => b"ENF",
            Self::Spells => b"ESF",
            Self::Classes => b"ECF",
        }
    }

    fn size(self) -> usize {
        match self {
            Self::Items => 58,
            Self::Npcs => 39,
            Self::Spells => 51,
            Self::Classes => 14,
        }
    }
}

pub fn number(bytes: &[u8]) -> u32 {
    bytes.iter().rev().fold(0, |value, &byte| {
        let digit = match byte {
            0 => 127,
            254 => 0,
            byte => byte - 1,
        };
        value * RADIX + u32::from(digit)
    })
}

pub fn maximum(width: usize) -> u32 {
    RADIX.pow(width as u32) - 1
}

fn write_number(bytes: &mut [u8], mut value: u32) {
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = if value != 0 || index == 0 {
            (value % RADIX + 1) as u8
        } else {
            254
        };
        value /= RADIX;
    }
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

#[derive(Clone, PartialEq)]
pub struct Record {
    name_len: u8,
    chant_len: u8,
    name: Vec<u8>,
    chant: Vec<u8>,
    data: Vec<u8>,
}

#[derive(Serialize)]
pub struct RecordView {
    id: usize,
    name: String,
    chant: String,
    values: Vec<u32>,
    empty: bool,
}

impl Record {
    fn blank(kind: Kind) -> Self {
        Self {
            name_len: 1,
            chant_len: 1,
            name: Vec::new(),
            chant: Vec::new(),
            data: vec![1; kind.size()],
        }
    }

    fn empty(&self) -> bool {
        self.name.is_empty()
            && self.chant.is_empty()
            && self.data.iter().all(|&byte| number(&[byte]) == 0)
    }

    fn set_string(&mut self, chant: bool, text: &str) -> io::Result<()> {
        let (encoded, _, failed) = WINDOWS_1252.encode(text);
        if failed || encoded.len() > maximum(1) as usize || text.contains('\0') {
            return Err(invalid(
                "Use up to 252 Windows-1252 characters and avoid null characters.",
            ));
        }
        if !chant && text == "eof" {
            return Err(invalid(
                "The name “eof” is reserved for the PUB end marker.",
            ));
        }
        let (current, length) = if chant {
            (&mut self.chant, &mut self.chant_len)
        } else {
            (&mut self.name, &mut self.name_len)
        };
        if current.as_slice() != encoded.as_ref() {
            *length = encoded.len() as u8 + 1;
            *current = encoded.into_owned();
        }
        Ok(())
    }

    fn write_to(&self, out: &mut Vec<u8>, has_chant: bool) {
        out.push(self.name_len);
        if has_chant {
            out.push(self.chant_len);
        }
        out.extend_from_slice(&self.name);
        out.extend_from_slice(&self.chant);
        out.extend_from_slice(&self.data);
    }
}

pub struct PubFile {
    kind: Kind,
    header: [u8; HEADER_SIZE],
    records: Vec<Record>,
    original_records: Vec<Record>,
    end: Option<Record>,
    tail: Vec<u8>,
}

fn take<'a>(input: &mut &'a [u8], count: usize) -> io::Result<&'a [u8]> {
    let (value, rest) = input
        .split_at_checked(count)
        .ok_or_else(|| invalid("Unexpected end of PUB data."))?;
    *input = rest;
    Ok(value)
}

impl PubFile {
    pub fn load(kind: Kind, folder: &Path) -> io::Result<Self> {
        let path = folder.join(kind.file());
        std::fs::read(&path)
            .and_then(|bytes| Self::parse(kind, &bytes))
            .map_err(|error| io::Error::new(error.kind(), format!("{} · {error}", path.display())))
    }

    /**
     * Keeps the original record bytes, optional EOF record, and trailing data
     * so the file can be exported byte for byte before any edits are made.
     */
    pub fn parse(kind: Kind, mut input: &[u8]) -> io::Result<Self> {
        let header: [u8; HEADER_SIZE] = take(&mut input, HEADER_SIZE)?.try_into().unwrap();
        if &header[..3] != kind.signature() {
            return Err(invalid("Incorrect PUB signature."));
        }
        let count = number(&header[7..9]) as usize;
        let mut records = Vec::with_capacity(count);
        for _ in 0..count {
            let name_len = take(&mut input, 1)?[0];
            let chant_len = if kind == Kind::Spells {
                take(&mut input, 1)?[0]
            } else {
                1
            };
            let name = take(&mut input, number(&[name_len]) as usize)?.to_vec();
            let chant = take(&mut input, number(&[chant_len]) as usize)?.to_vec();
            let data = take(&mut input, kind.size())?.to_vec();
            records.push(Record {
                name_len,
                chant_len,
                name,
                chant,
                data,
            });
        }
        let end = records
            .last()
            .is_some_and(|record| record.name == b"eof")
            .then(|| records.pop().unwrap());
        Ok(Self {
            kind,
            header,
            original_records: records.clone(),
            records,
            end,
            tail: input.to_vec(),
        })
    }

    pub fn changed(&self) -> bool {
        self.original_records != self.records
    }

    pub fn exported(&mut self) {
        self.header = self.output_header();
        self.original_records.clone_from(&self.records);
    }

    /**
     * Preserves the header of an untouched PUB. For edits, updates the count
     * and generates a distinct revision so the client can detect the change.
     */
    fn output_header(&self) -> [u8; HEADER_SIZE] {
        if !self.changed() {
            return self.header;
        }
        let mut header = self.header;
        write_number(
            &mut header[7..9],
            (self.records.len() + usize::from(self.end.is_some())) as u32,
        );
        let mut content = Vec::new();
        content.extend_from_slice(&header[..3]);
        content.extend_from_slice(&header[7..]);
        self.write_records(&mut content);
        let modulus = maximum(4);
        let mut revision = crc32fast::hash(&content) % (modulus + 1);
        if revision == number(&self.header[3..7]) {
            revision = (revision + 1) % (modulus + 1);
        }
        write_number(&mut header[3..7], revision);
        header
    }

    fn write_records(&self, output: &mut Vec<u8>) {
        for record in self.records.iter().chain(self.end.iter()) {
            record.write_to(output, self.kind == Kind::Spells);
        }
        output.extend_from_slice(&self.tail);
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut output = self.output_header().to_vec();
        self.write_records(&mut output);
        output
    }

    fn record(&self, id: usize) -> io::Result<&Record> {
        id.checked_sub(1)
            .and_then(|index| self.records.get(index))
            .ok_or_else(|| invalid("Entry ID does not exist."))
    }

    fn record_mut(&mut self, id: usize) -> io::Result<&mut Record> {
        id.checked_sub(1)
            .and_then(|index| self.records.get_mut(index))
            .ok_or_else(|| invalid("Entry ID does not exist."))
    }

    pub fn views(&self) -> Vec<RecordView> {
        (1..=self.records.len())
            .filter_map(|id| self.view(id).ok())
            .collect()
    }

    pub fn view(&self, id: usize) -> io::Result<RecordView> {
        let record = self.record(id)?;
        Ok(RecordView {
            id,
            name: WINDOWS_1252.decode(&record.name).0.into_owned(),
            chant: WINDOWS_1252.decode(&record.chant).0.into_owned(),
            values: crate::schema::fields(self.kind)
                .iter()
                .map(|field| number(&record.data[field.offset..field.offset + field.width]))
                .collect(),
            empty: record.empty(),
        })
    }

    pub fn set_string(&mut self, id: usize, chant: bool, value: &str) -> io::Result<RecordView> {
        if chant && self.kind != Kind::Spells {
            return Err(invalid("Only spells have a chant."));
        }
        self.record_mut(id)?.set_string(chant, value)?;
        self.view(id)
    }

    pub fn set_number(&mut self, id: usize, index: usize, value: u32) -> io::Result<RecordView> {
        let field = crate::schema::fields(self.kind)
            .get(index)
            .ok_or_else(|| invalid("Unknown field."))?;
        if value > maximum(field.width) {
            return Err(invalid(format!(
                "{} must be between 0 and {}.",
                field.label,
                maximum(field.width)
            )));
        }
        let bytes = &mut self.record_mut(id)?.data[field.offset..field.offset + field.width];
        if number(bytes) != value {
            write_number(bytes, value);
        }
        self.view(id)
    }

    pub fn add(&mut self, duplicate: Option<usize>) -> io::Result<RecordView> {
        if self.records.len() + usize::from(self.end.is_some()) >= MAX_COUNT {
            return Err(invalid(
                "This PUB has reached its maximum number of entries.",
            ));
        }
        let record = if let Some(id) = duplicate {
            self.record(id)?.clone()
        } else {
            let mut record = Record::blank(self.kind);
            record.set_string(false, "New entry")?;
            record
        };
        self.records.push(record);
        self.view(self.records.len())
    }

    /**
     * Clears the record in place to keep later IDs stable. Etheos derives
     * each entry's ID from its position in the PUB.
     */
    pub fn delete(&mut self, id: usize) -> io::Result<RecordView> {
        *self.record_mut(id)? = Record::blank(self.kind);
        self.view(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(kind: Kind, with_ending: bool) -> Vec<u8> {
        let mut bytes = kind.signature().to_vec();
        bytes.extend([2, 254, 254, 254, if with_ending { 3 } else { 2 }, 254, 3]);
        let mut entry = Record::blank(kind);
        entry.set_string(false, "Original").unwrap();
        entry.write_to(&mut bytes, kind == Kind::Spells);
        if with_ending {
            let mut end = Record::blank(kind);
            end.name = b"eof".to_vec();
            end.name_len = 4;
            end.write_to(&mut bytes, kind == Kind::Spells);
        }
        bytes
    }

    #[test]
    fn operations_preserve_ids_and_end_marker() {
        for kind in Kind::ALL {
            let original = data(kind, true);
            let mut file = PubFile::parse(kind, &original).unwrap();
            assert_eq!(file.encode(), original);
            assert_eq!(file.add(Some(1)).unwrap().id, 2);
            assert_eq!(file.add(None).unwrap().id, 3);
            file.set_string(2, false, "Café").unwrap();
            file.set_number(2, 0, 2).unwrap();
            if kind == Kind::Spells {
                file.set_string(2, true, "Test chant").unwrap();
            }
            file.delete(1).unwrap();
            let output = file.encode();
            assert_ne!(&output[3..7], &original[3..7]);
            assert_eq!(number(&output[7..9]), 4);
            let reread = PubFile::parse(kind, &output).unwrap();
            assert!(reread.view(1).unwrap().empty);
            assert_eq!(reread.view(2).unwrap().name, "Café");
            assert_eq!(reread.view(2).unwrap().values[0], 2);
            assert_eq!(reread.view(3).unwrap().name, "New entry");
            assert_eq!(reread.end.unwrap().name, b"eof");
            file.exported();
            assert!(!file.changed());
            assert_eq!(file.encode(), output);
        }
    }

    #[test]
    fn malformed_records_and_edits_are_rejected() {
        let mut bytes = data(Kind::Items, false);
        bytes.pop();
        assert!(PubFile::parse(Kind::Items, &bytes).is_err());
        let mut file = PubFile::parse(Kind::Items, &data(Kind::Items, false)).unwrap();
        assert!(file.set_number(1, 0, 253).is_err());
        assert!(file.set_string(1, false, "eof").is_err());
        assert!(file.set_string(1, false, "🍺").is_err());
        assert!(file.delete(0).is_err());
        assert!(!file.changed());
    }

    #[test]
    fn external_pubs_roundtrip_byte_for_byte() {
        let Some(directory) = std::env::var_os("RUSTYPUB_TEST_PUB_DIR") else {
            return;
        };
        for kind in Kind::ALL {
            let bytes = std::fs::read(Path::new(&directory).join(kind.file())).unwrap();
            let file = PubFile::parse(kind, &bytes).unwrap();
            assert_eq!(file.encode(), bytes, "{}", kind.file());
        }
    }

    #[test]
    fn schema_owns_every_record_byte_once() {
        for kind in Kind::ALL {
            let mut seen = vec![0; kind.size()];
            for field in crate::schema::fields(kind) {
                for count in &mut seen[field.offset..field.offset + field.width] {
                    *count += 1;
                }
            }
            assert!(seen.iter().all(|&count| count == 1), "{kind:?}");
        }
    }
}
