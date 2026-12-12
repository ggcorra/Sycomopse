import hid
import time
from hardware.razer_protocol import build_razer_report

target = None
for d in hid.enumerate(0x1532, 0x00B8):
    if d['interface_number'] == 0 and d['usage_page'] == 0x01 and d['usage'] == 0x02:
        target = d['path']
        break

h = hid.device()
h.open_path(target)

# Try setting button 0x60
# cmd_class=0x02, cmd_id=0x0c, data_size=0x0a
# payload: [0x01, controlIndex, layer, type, len, value, 0x00, 0x00, 0x00, 0x00]

def set_mapping(control_idx, btn_type, btn_len, btn_val):
    args = bytes([0x01, control_idx, 0x00, btn_type, btn_len, btn_val, 0x00, 0x00, 0x00, 0x00])
    rep = build_razer_report(0x02, 0x0c, 0x0a, args)
    h.send_feature_report(rep)
    time.sleep(0.05)
    resp = h.get_feature_report(0x00, 91)
    print(f"Set mapping status: {resp[1]}")
    return resp[1]

def get_mapping(control_idx):
    args = bytes([0x01, control_idx, 0x00] + [0x00]*7)
    rep = build_razer_report(0x02, 0x8c, 0x0a, args)
    h.send_feature_report(rep)
    time.sleep(0.05)
    resp = h.get_feature_report(0x00, 91)
    print(f"Get mapping status: {resp[1]}, data: {list(resp[9:19])}")
    return list(resp[9:19])

print("Testing writing button 0x60 to Disabled (0, 0, 0)...")
set_mapping(0x60, 0x00, 0x00, 0x00)
get_mapping(0x60)

print("Restoring button 0x60 to DPI cycle (6, 1, 6)...")
set_mapping(0x60, 0x06, 0x01, 0x06)
get_mapping(0x60)

h.close()
