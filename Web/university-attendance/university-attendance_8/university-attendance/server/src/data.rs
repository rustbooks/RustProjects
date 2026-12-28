//! Data access: SeaORM entities and schema. UUID keys, portable to PostgreSQL.
use sea_orm_migration::MigratorTrait;
use sea_orm::{Database, DatabaseConnection, DbErr, ActiveModelTrait, EntityTrait, Set, ColumnTrait, QueryFilter};
use uuid::Uuid;

macro_rules! entity {
    ($m:ident, $t:literal, $($(#[$a:meta])* $f:ident: $ty:ident),*) => {
        pub mod $m {
            use sea_orm::entity::prelude::*;
            #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
            #[sea_orm(table_name = $t)]
            pub struct Model {
                #[sea_orm(primary_key, auto_increment = false)]
                pub id: Uuid,
                $($(#[$a])* pub $f: $ty),*
            }
            #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
            pub enum Relation {}
            impl ActiveModelBehavior for ActiveModel {}
        }
    };
}
entity!(user, "users", #[sea_orm(unique)] email: String, name: String, role: String, password: String);
entity!(session, "sessions", #[sea_orm(unique)] token: String, user_id: Uuid, expires: i64);
entity!(attendance, "attendance", #[sea_orm(unique)] key: String, user_id: Uuid, day: String, check_in: i64, check_out: i64);
entity!(leave, "leaves", user_id: Uuid, kind: String, from_day: String, to_day: String, days: i64, reason: String, status: String, decided_by: Uuid);

entity!(member, "members", department: String);

entity!(joining, "joining", day: String);
entity!(holiday, "holidays", #[sea_orm(unique)] day: String, name: String);
entity!(adjustment, "adjustments", user_id: Uuid, day: String, t_in: String, t_out: String, reason: String, status: String, decided_by: Uuid);
entity!(closing, "closings", #[sea_orm(unique)] month: String, summary: String);
entity!(audit, "audit", actor: Uuid, action: String, at: i64);
entity!(rule, "leave_rules", #[sea_orm(unique)] kind: String, quota: i64, count_off: bool);
entity!(ledger, "leave_ledger", #[sea_orm(unique)] key: String, user_id: Uuid, kind: String, year: String, days: i64, note: String);

entity!(profile, "profiles", category: String, designation: String);
entity!(shift, "shifts", #[sea_orm(unique)] category: String, t_start: String, t_end: String, grace: i64, full_hours: i64);
entity!(quota, "category_quotas", #[sea_orm(unique)] key: String, days: i64);
entity!(campus, "campuses", #[sea_orm(unique)] name: String, lat: f64, lon: f64, radius_m: f64);

entity!(pw_flag, "password_flags", since: i64);

entity!(stage, "leave_stages", level: i64);
entity!(approval, "leave_approvals", leave_id: Uuid, actor: Uuid, level: String, action: String, comment: String);
entity!(lecture, "lectures", user_id: Uuid, day: String, subject: String, count: i64, status: String);
entity!(totp, "two_step", secret: String, enabled: bool, last_step: i64);

pub async fn connect(url: &str) -> Result<DatabaseConnection, DbErr> {
    let db = Database::connect(url).await?;
    crate::migration::Migrator::up(&db, None).await?;
    {
        for (kind, quota) in crate::domain::QUOTAS {
            if rule::Entity::find().filter(rule::Column::Kind.eq(kind)).one(&db).await?.is_some() { continue; }
            rule::ActiveModel { id: Set(Uuid::now_v7()), kind: Set(kind.into()), quota: Set(quota), count_off: Set(false) }.insert(&db).await?;
        }
    }
    Ok(db)
}
