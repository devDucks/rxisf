#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FITSKeyword {
    pub name: String,
    pub value: String,
    pub comment: String,
}
