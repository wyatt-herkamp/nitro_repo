use std::{fs::File, io, path::PathBuf};

use jiff::Timestamp;
use nr_core::storage::SerdeMime;
use tracing::{error, instrument};

/// Converts a SystemTime to a Timestamp.
///
/// Fails if the SystemTime is outside the range jiff can represent.
pub fn system_time_to_date_time(time: std::time::SystemTime) -> io::Result<Timestamp> {
    Timestamp::try_from(time).map_err(|err| {
        error!(?err, "Could not convert SystemTime to Timestamp");
        io::Error::new(io::ErrorKind::InvalidData, err)
    })
}

#[instrument]
pub fn mime_type_for_file(file: &File, path: PathBuf) -> Option<SerdeMime> {
    if path.extension().unwrap_or_default() == "nr-meta" {
        return Some(SerdeMime(super::FILE_META_MIME));
    }
    let mime = mime_guess::from_path(&path).first_or_octet_stream();
    Some(SerdeMime(mime))
}

pub trait MetadataUtils {
    /// Get the creation time of the file as a Timestamp.
    fn created_as_timestamp(&self) -> Result<Option<Timestamp>, io::Error>;

    fn created_as_timestamp_or_now(&self) -> Result<Timestamp, io::Error> {
        let time = self.created_as_timestamp()?.unwrap_or_else(Timestamp::now);
        Ok(time)
    }

    /// Get the modification time of the file as a Timestamp.
    fn modified_as_timestamp(&self) -> Result<Option<Timestamp>, io::Error>;

    fn modified_as_timestamp_or_now(&self) -> Result<Timestamp, io::Error> {
        let time = self.modified_as_timestamp()?.unwrap_or_else(Timestamp::now);
        Ok(time)
    }
}
impl MetadataUtils for std::fs::Metadata {
    fn created_as_timestamp(&self) -> Result<Option<Timestamp>, io::Error> {
        self.created()
            .ok()
            .map(system_time_to_date_time)
            .transpose()
    }
    fn modified_as_timestamp(&self) -> Result<Option<Timestamp>, io::Error> {
        self.modified()
            .ok()
            .map(system_time_to_date_time)
            .transpose()
    }
}
