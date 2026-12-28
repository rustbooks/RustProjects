"""Adds TEST data through the API. Use on a test database only. Server must be running."""
import getpass, json, os, urllib.request

A = "http://127.0.0.1:3000/api/v1"
token = ""
def post(path, body):
    req = urllib.request.Request(f"{A}/{path}", json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": f"Bearer {token}"})
    with urllib.request.urlopen(req) as r: return json.load(r)

token = post("login", {"username": "admin", "password": os.environ.get("ADMIN_PASSWORD") or getpass.getpass("admin password: ")})["token"]
services = [post("services", {"name": f"TEST {n}", "price_paise": str(p * 100)})["id"] for n, p in [("Consultation", 300), ("X-Ray", 450), ("Sonography", 900), ("Dressing", 150), ("Room per day", 1200)]]
patients = [post("patients", {"regi_no": f"TEST-{i}", "name": n, "gender": g, "mobile": f"900000000{i}", "age": str(a), "address": "Test address, Solapur"})["id"]
            for i, (n, g, a) in enumerate([("Test Asha", "female", 29), ("Test Ravi", "male", 45), ("Test Meena", "female", 61), ("Test Sunil", "male", 12)], 1)]
post("doctors", {"name": "Dr. Test", "specialization": "Orthopedic", "mobile": "9000000010", "emergency_mobile": "9000000011", "address": "Test address, Solapur"})
for i, p in enumerate(patients):
    post("appointments", {"patient_id": p, "date": "2026-12-28", "session": "Morning", "opd": "Orthopedic", "message": "Test visit"})
    post("bills", {"patient_id": p, "items": f"{services[i]}:1,{services[i + 1]}:2", "discount_type": "percent", "discount_value": str(i * 5),
                   "date": "2026-12-27", "bill_type": "IPD" if i % 2 else "OPD", "pay_mode": "Cash", "opd_type": "Orthopedic", "opd_no": "", "ipd_no": "", "doctor": "Dr. Test"})
print("Added 5 services, 4 patients, 4 appointments, 4 bills.")
