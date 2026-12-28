//! Recorded schema changes, applied at start-up. Add new steps at the end; never edit a released one.
//! Later column additions must check `has_column`, because a fresh database is built from current entities.
use crate::data::*;
use sea_orm::Schema;
use sea_orm_migration::prelude::*;

macro_rules! create {
    ($m:ident, $($e:ident),*) => {{ let s = Schema::new($m.get_database_backend()); $( $m.create_table(s.create_table_from_entity($e::Entity).if_not_exists().to_owned()).await?; )* }};
}
macro_rules! step {
    ($t:ident, $name:literal, $($e:ident),*) => {
        struct $t;
        impl MigrationName for $t { fn name(&self) -> &str { $name } }
        #[async_trait::async_trait]
        impl MigrationTrait for $t {
            async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> { create!(m, $($e),*); Ok(()) }
        }
    };
}
step!(Baseline, "m20261227_000001_baseline", user, session, attendance, leave, member, joining, holiday, adjustment, closing, audit, rule, ledger, profile, shift, quota, campus);
step!(ForcedPassword, "m20261227_000002_forced_password_change", pw_flag);

struct Workflow;
impl MigrationName for Workflow { fn name(&self) -> &str { "m20261227_000003_workflow_and_two_step" } }
#[async_trait::async_trait]
impl MigrationTrait for Workflow {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, sea_query::Expr};
        create!(m, stage, approval, lecture, totp);
        user::Entity::update_many().col_expr(user::Column::Role, Expr::value("hod")).filter(user::Column::Role.eq("approver")).exec(m.get_connection()).await?;
        Ok(())
    }
}

pub struct Migrator;
#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> { vec![Box::new(Baseline), Box::new(ForcedPassword), Box::new(Workflow)] }
}
