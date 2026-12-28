use uuid::Uuid;

#[derive(Clone, PartialEq, Debug)]
pub struct Doc {
    pub id: Uuid,
    pub name: String,
    pub path: Option<String>,
    pub content: String,
    pub dirty: bool,
}

impl Doc {
    pub fn new(name: String, path: Option<String>, content: String) -> Self {
        Self { id: Uuid::new_v4(), name, path, content, dirty: false }
    }
}
