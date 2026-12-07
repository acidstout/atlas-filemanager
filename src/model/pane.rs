
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FolderOrder {
    #[default]
    FoldersFirst,
    FoldersLast,
    Mixed,
}

impl FolderOrder {
    pub const ALL: [Self; 3] = [Self::FoldersFirst, Self::FoldersLast, Self::Mixed];
    #[must_use]
    pub const fn next(self) -> Self {
        match self { Self::FoldersFirst => Self::FoldersLast, Self::FoldersLast => Self::Mixed, Self::Mixed => Self::FoldersFirst }
    }
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::FoldersFirst => "folder_order_first",
            Self::FoldersLast => "folder_order_last",
            Self::Mixed => "folder_order_mixed",
        }
    }
    pub const fn label(self) -> &'static str {
        self.label_key()
    }
}

impl From<bool> for FolderOrder {
    fn from(first: bool) -> Self { if first { Self::FoldersFirst } else { Self::Mixed } }
}
