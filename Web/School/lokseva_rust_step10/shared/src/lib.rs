use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Role { Admin, Clerk, Teacher }

impl Role {
    pub fn as_str(self) -> &'static str {
        match self { Role::Admin => "admin", Role::Clerk => "clerk", Role::Teacher => "teacher" }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [Role::Admin, Role::Clerk, Role::Teacher].into_iter().find(|r| r.as_str() == s)
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Credentials { pub username: String, pub password: String }

#[derive(Serialize, Deserialize, Clone)]
pub struct NewUser { pub username: String, pub password: String, pub role: Role }

#[derive(Serialize, Deserialize, Clone)]
pub struct PasswordChange { pub old_password: String, pub new_password: String }

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct UserInfo { pub id: String, pub username: String, pub role: Role }

pub fn check_password(p: &str) -> Result<(), &'static str> {
    if p.chars().count() < 10 { return Err("Password needs at least 10 characters"); }
    if p.chars().all(|c| c.is_ascii_digit()) { return Err("Password cannot be only digits"); }
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
pub struct Field { pub name: &'static str, pub label: &'static str, pub max: usize, pub required: bool, pub input: &'static str, pub min: usize }

/// One setup list, as in the Django schSetup and seedData apps.
#[derive(Clone, Copy, PartialEq)]
pub struct Master {
    pub key: &'static str, pub title: &'static str, pub fields: &'static [Field],
    pub unique: &'static [&'static str], pub single: bool, pub import: bool,
    /// Columns shown in the table; empty means all.
    pub list: &'static [&'static str],
    /// true: every `unique` column must be unique by itself; false: the combination.
    pub each: bool,
}

pub type Row = std::collections::BTreeMap<String, String>;

const fn f(name: &'static str, label: &'static str, max: usize, required: bool) -> Field { Field { name, label, max, required, input: "text", min: 0 } }
const fn typed(name: &'static str, label: &'static str, max: usize, required: bool, input: &'static str) -> Field { Field { name, label, max, required, input, min: 0 } }
const fn full(name: &'static str, label: &'static str, min: usize, max: usize, required: bool, input: &'static str) -> Field { Field { name, label, max, required, input, min } }
const fn m(key: &'static str, title: &'static str, fields: &'static [Field], import: bool) -> Master { Master { key, title, fields, unique: &["name"], single: false, import, list: &[], each: false } }

pub const MASTERS: &[Master] = &[
    Master { key: "primary", title: "Admission", single: false, import: true, each: true, unique: &["prn", "aadhar", "email"],
        list: &["prn", "lname", "fname", "adm_class", "admission_faculty", "division", "admyear"], fields: &[
        full("prn", "Registration Number", 1, 50, true, "text"),
        full("lname", "Last Name", 1, 20, true, "text"),
        full("fname", "First Name", 1, 20, true, "text"),
        full("faname", "Father Name", 1, 20, true, "text"),
        full("moname", "Mother Name", 1, 20, true, "text"),
        full("mrname", "Name in Devnagari", 2, 50, false, "text"),
        full("aadhar", "Aadhar", 12, 12, true, "digits"),
        full("saral_id", "Saral ID", 1, 25, false, "text"),
        full("sex", "Gender", 0, 6, true, "select:MALE|FEMALE|OTHER"),
        full("dob", "Date of Birth", 0, 10, true, "date"),
        full("pob", "Place of Birth", 3, 100, true, "text"),
        full("nationality", "Nationality", 0, 15, true, "select:INDIAN|AFGHAN|BANGLADESHI|NEPALESE"),
        full("tongue", "Mother Tongue", 0, 36, true, "ref:mothertongue"),
        full("religion", "Religion", 0, 36, true, "ref:religion"),
        full("cast", "Caste", 0, 36, true, "ref:caste"),
        full("subcast", "Sub-caste", 0, 36, false, "ref:subcaste"),
        full("minority", "Minority", 0, 4, true, "select:YES|NO"),
        full("bgroup", "Blood Group", 0, 4, false, "select:A|A+|A-|B|B+|B-|AB|AB+|AB-|O|O+|O-"),
        full("pwd", "Person With Disability", 0, 4, true, "select:YES|NO"),
        full("pwdcat", "PWD Category", 0, 50, false, "select:Blindness|Low-Vision|Hearing Impairment|Speech and Language Disability|Locomotor Disability|Mental Illness|Specific Learning Disability|Cerebral Palsy|Autism Spectrum Disorder|Multiple Disability including deaf, blindness|Leprosy Cured Persons|Dwarfism|Intellectual Disability|Muscular Dystrophy|Chronic Neurological Conditions|Multiple Sclerosis|Thalassemia|Hemophilla|Sickle Cell Disease|Acid Attack victim|Parkinson’s Disease"),
        full("admdate", "Admission Date", 0, 10, true, "date"),
        full("adm_class", "Admission Standard", 0, 2, true, "select:1|2|3|4|5|6|7|8|9|10|11|12"),
        full("admission_faculty", "Stream (class 11 and 12)", 0, 20, false, "select:SCIENCE|COMMERCE|ARTS|VOCATIONAL"),
        full("division", "Division", 0, 36, false, "ref:division"),
        full("rollno", "Roll Number", 1, 10, false, "text"),
        full("admtype", "Admission Type", 0, 20, true, "select:FRESHER|REPETER|ONE TIME FAILED|ATKT|FORM 17"),
        full("lateadm", "Late Admission", 0, 4, true, "select:YES|NO"),
        full("hostel", "Hostel Required", 0, 4, true, "select:YES|NO"),
        full("last_school", "Last Attended School", 0, 36, false, "ref:otherschool"),
        full("last_class", "Last Class Attended", 0, 10, false, "select:1|2|3|4|5|6|7|8|9|10|11"),
        full("sec8pass", "Passed Class 8", 0, 3, false, "select:YES|NO"),
        full("sec8passdate", "Class 8 Pass Date", 0, 10, false, "date"),
        full("prevlcsrno", "Previous LC Sr No", 1, 10, false, "text"),
        full("prevprn", "Previous Registration Number", 1, 50, false, "text"),
        full("note", "Note", 4, 100, false, "textarea"),
        full("fa_mob", "Father Mobile", 10, 10, false, "digits"),
        full("mo_mob", "Mother Mobile", 10, 10, false, "digits"),
        full("fa_occu", "Father Occupation", 3, 15, false, "text"),
        full("mo_occu", "Mother Occupation", 3, 15, false, "text"),
        full("fam_income", "Annual Income", 3, 10, false, "text"),
        full("bpl", "BPL", 0, 4, true, "select:YES|NO"),
        full("gis", "Guardian is", 0, 10, true, "select:FATHER|MOTHER|OTHER"),
        full("ganame", "Guardian Name", 4, 50, false, "text"),
        full("ga_mob", "Guardian Mobile", 10, 10, false, "digits"),
        full("ga_occu", "Guardian Occupation", 2, 15, false, "text"),
        full("ga_relation", "Guardian Relation", 2, 15, false, "text"),
        full("gaddress", "Guardian Address", 4, 100, false, "textarea"),
        full("email", "Email", 4, 50, true, "email"),
        full("areaType", "Rural/Urban", 0, 6, true, "select:RURAL|URBAN"),
        full("caddress", "Current Address", 4, 100, true, "textarea"),
        full("ca_is_pa_addr", "Current Address is Permanent", 0, 3, true, "select:YES|NO"),
        full("paddress", "Permanent Address", 4, 100, false, "textarea"),
        full("baccount", "Bank Account Number", 1, 15, false, "text"),
        full("bankname", "Bank Name", 2, 20, false, "text"),
        full("ifsc", "IFSC Code", 2, 15, false, "text"),
        full("branch", "Branch Name", 2, 15, false, "text"),
        full("micr", "MICR Code", 2, 15, false, "text"),
        full("admyear", "Admission Year", 0, 4, false, "auto"),
    ] },
    Master { key: "scheme", title: "Scholarship Schemes", single: false, import: true, each: false, unique: &["name"], list: &[], fields: &[
        f("name", "Scholarship Name", 200, true), typed("gender", "For", 6, true, "select:ALL|MALE|FEMALE"), typed("category", "Caste Category (blank = all)", 36, false, "ref:category"),
        typed("classfrom", "From Class", 2, true, "number"), typed("classto", "To Class", 2, true, "number"), typed("amount", "Amount per Month", 5, true, "number"), typed("months", "Number of Months", 2, true, "number")] },
    Master { key: "staff", title: "Staff (for ID cards)", single: false, import: true, each: true, unique: &["empid"],
        list: &["empid", "lname", "fname", "designation", "mobile"], fields: &[
        f("empid", "Employee ID", 20, true), f("lname", "Surname", 20, true), f("fname", "First Name", 20, true), f("faname", "Father / Husband Name", 20, false),
        typed("designation", "Designation", 36, true, "ref:designation"), typed("dob", "Date of Birth", 10, false, "date"),
        typed("bgroup", "Blood Group", 4, false, "select:A|A+|A-|B|B+|B-|AB|AB+|AB-|O|O+|O-"), full("mobile", "Mobile", 10, 10, false, "digits"),
        typed("address", "Address", 100, false, "textarea")] },
    Master { key: "school", title: "School Information", single: true, import: false, list: &[], each: false, unique: &[], fields: &[
        f("orgName", "Organization Name", 100, false), f("schName", "School Name", 100, false), f("areaType", "Area Type", 6, false),
        f("address", "Address", 200, false), f("state", "State", 20, false), f("district", "District", 20, false),
        f("taluka", "Taluka", 20, false), f("village", "Village", 20, false), typed("email_sch", "School Email", 50, true, "email"),
        typed("email_org", "Organization Email", 50, false, "email"), f("phone1", "Phone 1", 10, true), f("phone2", "Phone 2", 10, false),
        f("fax", "FAX", 10, false), typed("doe", "Date of Establishment", 10, true, "date"), f("udise", "U-DISE Number", 50, true),
        f("indxNumber", "Index Number", 50, false), f("grn", "Government Recognition Number", 50, true), f("website", "Website", 50, true), f("board", "Board", 50, false), f("medium", "Medium", 30, false)] },
    m("year", "Academic Years", &[f("name", "Year", 10, true)], false),
    m("division", "Divisions", &[f("name", "Division", 2, true)], false),
    m("religion", "Religions", &[f("name", "ReligionName", 20, true)], true),
    m("category", "Caste Categories", &[f("name", "CasteCategoryName", 20, true)], true),
    m("caste", "Castes", &[f("name", "CasteName", 50, true), typed("category", "Caste Category", 36, false, "ref:category")], true),
    m("subcaste", "Sub-castes", &[f("name", "SubCasteName", 20, true)], true),
    m("mothertongue", "Mother Tongues", &[f("name", "Mother Tongue", 15, true)], true),
    m("designation", "Designations", &[f("name", "Designation", 20, true)], true),
    m("lcremark", "LC Remarks", &[f("name", "LC Remark", 200, true)], true),
    m("otherschool", "Other Schools", &[f("name", "School Name", 200, true)], true),
    Master { key: "holiday", title: "Holidays", single: false, import: false, list: &[], each: false, unique: &["name", "date"],
        fields: &[f("name", "Holiday Name", 20, true), typed("date", "Date", 10, true, "date")] },
    Master { key: "lcmaxcount", title: "LC Maximum Count", single: true, import: false, list: &[], each: false, unique: &[], fields: &[typed("lc_max", "Maximum LC copies", 2, true, "number")] },
];

pub fn master(key: &str) -> Option<&'static Master> { MASTERS.iter().find(|m| m.key == key) }

/// Scanned documents of a student: (key, label, maximum KB).
pub const DOCUMENTS: &[(&str, &str, usize)] = &[
    ("std_img", "Student Photo", 60), ("marks_img", "Last year marksheet", 150), ("prv_lc_img", "Previous School LC", 150),
    ("addhar_img", "Aadhar Card", 150), ("cast_img", "Caste Certificate", 150), ("castvald_img", "Caste Validity Certificate", 150),
    ("nationality_img", "Nationality Certificate", 150), ("noncrimy_img", "Non-Creamylayer Certificate", 150), ("birth_img", "Birth Certificate", 150),
];

pub fn check_field(f: &Field, v: &str) -> Result<(), String> {
    let n = v.chars().count();
    if v.is_empty() { return if f.required { Err(format!("{} is required", f.label)) } else { Ok(()) }; }
    if n > f.max || n < f.min {
        return Err(if f.min == f.max { format!("{} needs {} characters", f.label, f.max) } else { format!("{} needs {} to {} characters", f.label, f.min, f.max) });
    }
    if f.input == "email" && !v.contains('@') { return Err(format!("{} is not a valid email", f.label)); }
    if (f.input == "number" || f.input == "digits") && !v.chars().all(|c| c.is_ascii_digit()) { return Err(format!("{} must contain digits only", f.label)); }
    if f.input == "date" && to_iso(v).as_deref() != Some(v) { return Err(format!("{} must be a valid date as DD-MM-YYYY", f.label)); }
    if let Some(options) = f.input.strip_prefix("select:") {
        if !options.split('|').any(|o| o == v) { return Err(format!("{}: choose one of {}", f.label, options.replace('|', ", "))); }
    }
    Ok(())
}

pub fn validate(m: &Master, row: &Row) -> Result<Row, String> {
    let mut out = Row::new();
    for f in m.fields {
        let v = row.get(f.name).map(|s| s.trim()).unwrap_or("").to_string();
        let v = if f.input == "date" { to_iso(&v).unwrap_or(v) } else { v };
        check_field(f, &v)?;
        out.insert(f.name.into(), v);
    }
    if ["lcremark", "otherschool"].contains(&m.key) && out["name"].eq_ignore_ascii_case("NA") { return Err("NA is not allowed".into()); }
    if m.key == "primary" {
        if ["11", "12"].contains(&out["adm_class"].as_str()) && out["admission_faculty"].is_empty() { return Err("Stream is required for class 11 and 12".into()); }
        // Academic year starts in June, as in the Django app.
        let date = &out["admdate"];
        let year: u32 = date[..4].parse().map_err(|_| "Invalid admission date")?;
        let month: u32 = date[5..7].parse().map_err(|_| "Invalid admission date")?;
        out.insert("admyear".into(), if month <= 5 { year - 1 } else { year }.to_string());
        if out["ca_is_pa_addr"] == "YES" && out["paddress"].is_empty() { let c = out["caddress"].clone(); out.insert("paddress".into(), c); }
    }
    Ok(out)
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Move { pub ids: Vec<String>, pub action: String, pub division: String, #[serde(default)] pub stream: String }

#[derive(Serialize, Deserialize, Clone, Default, PartialEq)]
pub struct LcRequest {
    pub ids: Vec<String>, pub leaving: String, pub issue: String, pub progress: String, pub conduct: String,
    pub reason: String, pub remarks: String, pub studying: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct ClassRef { pub id: String, pub class: String }

#[derive(Serialize, Deserialize, Clone, Default, PartialEq)]
pub struct BonafideRequest { pub students: Vec<ClassRef>, pub issue: String, pub purpose: String }

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct RollNo { pub id: String, pub class: String, pub rollno: String }

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Mark { pub id: String, pub present: bool }

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Attendance { pub date: String, pub class: String, pub marks: Vec<Mark> }

/// Dates are stored as YYYY-MM-DD (so they sort) and shown as DD-MM-YYYY.
/// Accepts either form, with '-' or '/', and rejects impossible dates.
pub fn to_iso(v: &str) -> Option<String> {
    let p: Vec<&str> = v.trim().split(['-', '/']).collect();
    if p.len() != 3 || !p.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit())) { return None; }
    let (y, m, d) = if p[0].len() == 4 { (p[0], p[1], p[2]) } else { (p[2], p[1], p[0]) };
    if y.len() != 4 || m.len() > 2 || d.len() > 2 { return None; }
    let (y, m, d): (u32, u32, u32) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    let last = match m { 2 => if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 }, 4 | 6 | 9 | 11 => 30, 1..=12 => 31, _ => return None };
    (d >= 1 && d <= last).then(|| format!("{y:04}-{m:02}-{d:02}"))
}

/// Stored date to DD-MM-YYYY; anything else is returned unchanged.
pub fn show_date(v: &str) -> String {
    match to_iso(v) { Some(i) => format!("{}-{}-{}", &i[8..], &i[5..7], &i[..4]), None => v.to_string() }
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Award { pub scheme: String, pub year: String, pub students: Vec<String> }

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct UserEdit { pub username: String, pub role: Role }

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct PasswordReset { pub password: String }
