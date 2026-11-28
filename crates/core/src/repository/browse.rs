use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::project::ProjectResolution;
use crate::storage::{FileHashes, SerdeMime};

#[derive(Debug, Serialize, Deserialize, Clone, ToSchema)]
#[serde(tag = "type", content = "value")]
#[allow(clippy::large_enum_variant)]
pub enum BrowseFile {
    File {
        name: String,
        file_size: u64,
        mime_type: Option<SerdeMime>,
        file_hash: FileHashes,
        /// Last time it was modified.
        #[schema(value_type = String, format = DateTime)]
        modified: jiff::Timestamp,
        /// The first time it was created.
        #[schema(value_type = String, format = DateTime)]
        created: jiff::Timestamp,
    },
    Directory {
        name: String,
        number_of_files: usize,
        //modified: jiff::Timestamp,
    },
}
#[derive(Debug, Serialize, Deserialize, Clone, ToSchema)]
pub struct BrowseResponse {
    pub files: Vec<BrowseFile>,
    /// The project contained in the path
    ///
    /// None if the check_for_project is false
    pub project_resolution: Option<ProjectResolution>,
}
