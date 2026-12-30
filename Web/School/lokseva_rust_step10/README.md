# Lokseva (Rust), module 1: login and users

Build on Windows: run build.bat, then run dist\lokseva.exe and open http://127.0.0.1:8080.

The database lokseva.db is created in the folder you run it from. No seed data.
On first run, enter a username and a password of 10+ characters, then "First-time setup".

API: POST /api/v1/setup, /api/v1/login, /api/v1/logout, /api/v1/users (admin), /api/v1/password; GET /api/v1/me.


## Step 2: setup data
School information, years, divisions, religion, caste category, caste, sub-caste, mother tongue,
designation, LC remark, other schools, holidays, LC maximum count. Add, edit, delete, search, Excel
export; Excel import for the eight lists that had it. Admin and clerk can write; only admin deletes.
Add user and change password are in "Users and password".

Not yet converted: FAQ page, email password reset, contact page, audit log, admissions and later modules.
Styling is Tailwind 4. ui/src/style.css is generated, so build.bat needs no Node. After changing classes, run in ui:
    npx @tailwindcss/cli@4.1.11 -i tailwind.css -o src/style.css --minify
(first: npm i tailwindcss@4.1.11)

## Admission and academics (classes 1 to 12)
One Admission screen for all classes; a stream is required for 11 and 12. Nine document uploads, Excel import/export.
Promote, repeat or demote; leaving certificates (original plus 5 duplicates); bonafide certificates; ID cards;
reports with Excel export; database backup (Users and password page).
Fill in School Information first: certificates print their heading from it.
To restore a backup: stop the program and replace lokseva.db with the backup file.
No student logins. Not converted: scholarships, attendance, staff, front desk, study material, website pages,
teacher/principal termination approval.

## School details, roll numbers, class lists
The app name, logo and every certificate heading come from School Information (upload the logo there; add Board and Medium).
Assign Roll Numbers: choose year and class, auto assign (by name, girls first or boys first) or type them, then Save.
Roll numbers are unique within year, class and division, and cleared on promotion or repeat.
Lists are in class, division and roll number order with boy, girl and total counts. Reports has a printable list.

## Staff ID cards
Add staff under Staff (ID cards only), upload a photo with the Photo button, then print from ID Cards > Staff.
Auto assign roll numbers sorts by surname (then first and father name) within each division.

## Attendance
Choose date and class (stream and division optional), untick absentees and save. Sundays, holidays and future
dates are refused. Monthly register: choose class and month, then print (A4 landscape) or export to Excel.
Teachers can mark attendance.

## Dates and scholarships
All dates are typed and shown as DD-MM-YYYY (register month as MM-YYYY), including Excel files and printouts.
Scholarship setup: name, who it is for, class range, amount per month and months.
Scholarships: choose a scheme and year, select eligible students and give it. One per student, scheme and year.
Excel export with grand total.

## Users and calendar
Administrators can list, edit (name, role), reset passwords and remove users. Your own account cannot be removed or
re-roled here, so one administrator always remains.
Forgotten administrator password: stop the program, then in its folder run  lokseva.exe reset-password <username>
Date boxes accept typing in DD-MM-YYYY or picking from the calendar button.

## Activity log
Administrators see the latest 500 successful changes (date, user, action) on the Activity Log page.
Sign-ins, passwords and record contents are not logged. All entries stay in the database.
