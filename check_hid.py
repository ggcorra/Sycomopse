import hid
import time
from hardware.razer_protocol import build_razer_report

devices = hid.enumerate(0x1532, 0x00B8)
target = None
for d in devices:
    if d['interface_number'] == 0 and d['usage_page'] == 0x01 and d['usage'] == 0x02:
        target = d['path']
        break

if not target:
    print("Target not found")
    exit(1)

h = hid.device()
h.open_path(target)

def query(name, cmd_class, cmd_id, data_size, args):
    rep = build_razer_report(cmd_class, cmd_id, data_size, args)
    h.send_feature_report(rep)
    time.sleep(0.05)
    resp = h.get_feature_report(0x00, 91)
    print(f"--- {name} ---")
    print(f"Status: {resp[1]}")
    print(f"Data: {list(resp[8:24])}")
    return resp

# 1. FW version
r_fw = query("Firmware", 0x00, 0x81, 0x02, bytes([0x00, 0x00]))
print(f"Firmware Version: v{r_fw[9]}.{r_fw[10]}")

# 2. Serial number
r_sn = query("Serial", 0x00, 0x82, 0x16, bytes([0x00]*22))
serial = bytes(r_sn[9:31]).decode('ascii', errors='ignore').strip('\x00')
print(f"Serial Number: '{serial}'")

# 3. Read button 0x60 (DPI button)
r_btn = query("Button 0x60", 0x02, 0x8c, 0x0a, bytes([0x01, 0x60, 0x00] + [0x00]*7))
print(f"Button 0x60 Raw payload: {list(r_btn[8:20])}")

h.close()
