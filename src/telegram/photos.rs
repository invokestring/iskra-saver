use paperplane::types::PhotoSize;

fn area_then_size(size: &PhotoSize) -> (i64, i64) {
    (size.width * size.height, size.file_size.unwrap_or_default())
}

pub fn largest(photos: &[PhotoSize]) -> Option<&PhotoSize> {
    photos.iter().max_by_key(|size| area_then_size(size))
}
