//! Data access: draft storage through SeaORM.
use crate::model::Doc;
use sea_orm::{entity::prelude::*, sea_query::OnConflict, ConnectionTrait, Database, Set};

mod draft {
    use sea_orm::entity::prelude::*;
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
    #[sea_orm(table_name = "drafts")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        pub name: String,
        pub path: Option<String>,
        pub content: String,
        pub dirty: bool,
    }
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}
    impl ActiveModelBehavior for ActiveModel {}
}

#[derive(Clone)]
pub struct Repo(DatabaseConnection);

impl Repo {
    pub async fn open(url: &str) -> Result<Self, DbErr> {
        let db = Database::connect(url).await?;
        db.execute_unprepared(include_str!("../migrations/0001_drafts.sql")).await?;
        Ok(Self(db))
    }
    pub async fn save(&self, d: &Doc) -> Result<(), DbErr> {
        let row = draft::ActiveModel {
            id: Set(d.id), name: Set(d.name.clone()), path: Set(d.path.clone()),
            content: Set(d.content.clone()), dirty: Set(d.dirty),
        };
        use draft::Column::*;
        draft::Entity::insert(row)
            .on_conflict(OnConflict::column(Id).update_columns([Name, Path, Content, Dirty]).to_owned())
            .exec(&self.0).await?;
        Ok(())
    }
    pub async fn all(&self) -> Result<Vec<Doc>, DbErr> {
        Ok(draft::Entity::find().all(&self.0).await?.into_iter()
            .map(|m| Doc { id: m.id, name: m.name, path: m.path, content: m.content, dirty: m.dirty })
            .collect())
    }
    pub async fn delete(&self, id: Uuid) -> Result<(), DbErr> {
        draft::Entity::delete_by_id(id).exec(&self.0).await?;
        Ok(())
    }
}

/// Per-user SQLite file.
pub fn default_url() -> String {
    let dir = if cfg!(target_os = "android") {
        "/data/data/com.example.fileeditor/files".into()
    } else {
        let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or(".".into());
        format!("{home}/.fileeditor")
    };
    let _ = std::fs::create_dir_all(&dir);
    format!("sqlite://{dir}/drafts.db?mode=rwc")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn round_trip() {
        let repo = Repo::open("sqlite::memory:").await.unwrap();
        let mut d = Doc::new("a.rs".into(), None, "x".into());
        repo.save(&d).await.unwrap();
        d.content = "y".into();
        repo.save(&d).await.unwrap();
        assert_eq!(repo.all().await.unwrap(), vec![d.clone()]);
        repo.delete(d.id).await.unwrap();
        assert!(repo.all().await.unwrap().is_empty());
    }
}
