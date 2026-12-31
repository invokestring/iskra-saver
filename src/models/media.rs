#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaBanner {
    pub payload: Vec<u8>,
    pub animated: bool,
    pub file_name: String,
}
