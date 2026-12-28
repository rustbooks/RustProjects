"""Copy the old Django SQLite data into a new, empty-or-partial clinic.db.
Usage: python3 migrate.py old_db.sqlite3 clinic.db [old_media_dir]   (start the server once first)"""
import base64, json, pathlib, sqlite3, sys, uuid

old = sqlite3.connect(sys.argv[1]); old.row_factory = sqlite3.Row
new = sqlite3.connect(sys.argv[2]); new.execute("PRAGMA foreign_keys=ON")
media = pathlib.Path(sys.argv[3]) if len(sys.argv) > 3 else None
ids, skipped = {}, []

def paise(v):
    try: return round(float(v or 0) * 100)
    except ValueError: return 0
def uid(table, key): return str(uuid.uuid5(uuid.NAMESPACE_URL, f"clinicbill/{table}/{key}"))
def put(table, row, label):
    try: new.execute(f"INSERT INTO {table} ({','.join(row)}) VALUES ({','.join('?' * len(row))})", list(row.values())); return True
    except sqlite3.IntegrityError as e: skipped.append(f"{label}: {e}"); return False
def rows(t): return old.execute(f'SELECT * FROM "{t}"')

for r in rows("services_service"):
    put("services", dict(id=uid("s", r["id"]), name=r["name"], price_paise=paise(r["price"])), f"service {r['id']}")
for r in rows("patient_patientregister"):
    i = uid("p", r["id"])
    if not put("patients", dict(id=i, regi_no=r["regi"], name=r["name"], gender=r["gender"] or "other", mobile=r["mobile"] or "", age=int(r["age"]) if str(r["age"] or "").isdigit() else 0, address=r["address"] or ""), f"patient {r['id']}"): continue
    ids[r["id"]] = (i, r["name"])
    f = media / r["photo"] if media and r["photo"] else None
    if f and f.is_file():
        kind = "png" if f.suffix.lower() == ".png" else "jpeg"
        put("patient_photos", dict(id=i, data=f"data:image/{kind};base64," + base64.b64encode(f.read_bytes()).decode()), f"photo {r['id']}")
for r in rows("appointment_appointment"):
    if r["name_id"] in ids:
        put("appointments", dict(id=uid("a", r["id"]), patient_id=ids[r["name_id"]][0], date=r["appointment_date"], session=r["appointment_session"] or "", opd=r["appointment_opd"] or "", message=r["message"] or ""), f"appointment {r['id']}")
for r in rows("billGen_bill"):
    if r["patient_id"] not in ids: skipped.append(f"bill {r['id']}: no patient"); continue
    split = lambda k: (r[k] or "").split(",")
    items = [dict(name=n, qty=int(float(q or 1)), price_paise=paise(p)) for n, q, p in zip(split("service"), split("quntity"), split("price")) if n]
    percent = "%" in (r["distype"] or "")
    put("bills", dict(id=uid("b", r["id"]), bill_no=r["billno"], patient_id=ids[r["patient_id"]][0], items=json.dumps(items), discount_type="percent" if percent else "amount", discount_value=int(float(r["discount"] or 0)) if percent else paise(r["discount"]), date=r["billdate"], bill_type=r["billtype"] or "", pay_mode=r["pmode"] or "", opd_type=r["opdtype"] or "", opd_no=r["opdnum"] or "", ipd_no=r["ipdnum"] or "", doctor=r["drname"] or "", patient_name=ids[r["patient_id"]][1], subtotal_paise=paise(r["total"]), total_paise=paise(r["gtotal"])), f"bill {r['id']}")
new.commit()
for t in ["services", "patients", "appointments", "bills", "patient_photos"]: print(t, new.execute(f"SELECT COUNT(*) FROM {t}").fetchone()[0])
print("skipped:", len(skipped), *skipped[:50], sep="\n")
