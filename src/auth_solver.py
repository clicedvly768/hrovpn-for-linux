#!/usr/bin/env python3
# -*- coding: utf-8 -*-
import sys
import os
import json
import base64
import io
import re
import requests
from PIL import Image, ImageFilter
import numpy as np

URL = "https://hirovpn.com/en/login"
ACCOUNT_URL = "https://hirovpn.com/en/account"

# Action IDs can be configured via http-client.env.json or environment variables
GEN_ACTION = os.environ.get("HIROVPN_ACTION_GEN", "nope-u-dont-have-access-for-this-information")
VER_ACTION = os.environ.get("HIROVPN_ACTION_VER", "nope-u-dont-have-access-for-this-information")
OTP_ACTION = os.environ.get("HIROVPN_ACTION_OTP", "nope-u-dont-have-access-for-this-information")
SIGN_IN_ACTION = os.environ.get("HIROVPN_ACTION_SIGNIN", "nope-u-dont-have-access-for-this-information")

UA = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36"
SETTINGS_PATH = os.path.expanduser("~/.config/hirovpn/settings.json")
HTTP_SPEC_PATH = os.path.abspath(os.path.join(os.path.dirname(__file__), "../hirovpn.http"))
ENV_PATH = os.path.abspath(os.path.join(os.path.dirname(__file__), "../http-client.env.json"))

# Attempt to load custom actions from http-client.env.json if present
if os.path.exists(ENV_PATH):
    try:
        with open(ENV_PATH, "r", encoding="utf-8") as f:
            env_data = json.load(f)
            dev_env = env_data.get("development", {})
            GEN_ACTION = dev_env.get("action_generate_captcha", GEN_ACTION)
            VER_ACTION = dev_env.get("action_verify_captcha", VER_ACTION)
            OTP_ACTION = dev_env.get("action_otp", OTP_ACTION)
            SIGN_IN_ACTION = dev_env.get("action_signin", SIGN_IN_ACTION)
    except Exception:
        pass

DEBUG_HTTP = os.environ.get("DEBUG_HTTP", "0") == "1"


def log_http_request(method, url, headers=None, data=None, files=None):
    if not DEBUG_HTTP:
        return
    print("\n" + "-" * 60)
    print("### [HTTP CLIENT REQUEST]")
    print(f"{method.upper()} {url}")
    if headers:
        for k, v in headers.items():
            if k.lower() == "next-action":
                v = f"{v[:6]}...{v[-4:]} [masked]"
            print(f"{k}: {v}")
    print()
    if data:
        print(data if isinstance(data, str) else repr(data))
    if files:
        for k, v in files.items():
            val = v[1] if isinstance(v, tuple) else v
            print(f"  [Multipart Field] {k} = {val}")
    print("-" * 60)


def log_http_response(resp):
    if not DEBUG_HTTP:
        return
    print("\n" + "-" * 60)
    print(f"### [HTTP SERVER RESPONSE: {resp.status_code} {resp.reason}]")
    for k, v in resp.headers.items():
        print(f"{k}: {v}")
    print()
    if len(resp.text) > 300:
        print(resp.text[:300] + f"\n... [truncated, total {len(resp.text)} bytes]")
    else:
        print(resp.text)
    print("-" * 60 + "\n")


def get_chunk(t, prefix):
    p = t.find(f"{prefix}:T")
    if p == -1:
        raise ValueError(f"Chunk {prefix} not found")
    comma = t.find(",", p)
    hex_len = t[p + len(prefix) + 2 : comma]
    byte_len = int(hex_len, 16)
    content = t[comma + 1 : comma + 1 + byte_len]
    b64 = content.split("base64,", 1)[1].rstrip("\r\n\"")
    b64 += "=" * (-len(b64) % 4)
    return Image.open(io.BytesIO(base64.b64decode(b64))).convert("RGBA")


def solve_and_send_otp(email):
    s = requests.Session()
    s.headers.update({"User-Agent": UA})

    # Generate captcha
    headers_gen = {"Next-Action": GEN_ACTION, "User-Agent": UA}
    log_http_request("POST", URL, headers=headers_gen, data="[]")
    try:
        r = s.post(URL, headers=headers_gen, data="[]", timeout=12)
        log_http_response(r)
    except Exception as e:
        return {"success": False, "error": f"Connection error: {e}"}

    if r.status_code != 200:
        return {"success": False, "error": f"Failed to generate captcha (HTTP {r.status_code})"}

    text = r.text
    meta_idx = text.rfind('{"captcha_id"')
    if meta_idx == -1:
        return {"success": False, "error": "Invalid captcha response format"}

    meta = json.loads(text[meta_idx:].rstrip("}\n") + "}")
    captcha_id = meta["captcha_id"]
    piece_y = meta["piece_y"]

    bg = get_chunk(text, "2")
    piece = get_chunk(text, "3")

    # Contour correlation
    piece_arr = np.array(piece)
    mask = piece_arr[:, :, 3] > 128
    mask_img = Image.fromarray((mask * 255).astype(np.uint8))
    mask_edge = np.array(mask_img.filter(ImageFilter.FIND_EDGES)) > 100

    bg_gray = bg.convert("L")
    bg_edge = np.array(bg_gray.filter(ImageFilter.FIND_EDGES))

    scores = []
    for x in range(bg.size[0] - 50):
        patch_edge = bg_edge[piece_y : piece_y + 50, x : x + 50]
        score = (patch_edge * mask_edge).sum()
        scores.append((score, x))

    scores.sort(reverse=True)
    best_x = scores[0][1]

    # Verify captcha
    headers_ver = {
        "Next-Action": VER_ACTION,
        "Content-Type": "text/plain;charset=UTF-8",
        "User-Agent": UA,
    }
    payload_ver = json.dumps([{"captcha_id": captcha_id, "x_position": best_x}])
    log_http_request("POST", URL, headers=headers_ver, data=payload_ver)
    r_ver = s.post(URL, headers=headers_ver, data=payload_ver, timeout=12)
    log_http_response(r_ver)

    if "Captcha verified successfully" not in r_ver.text:
        # Fallback to second best coordinate candidate
        if len(scores) > 1:
            second_x = scores[1][1]
            payload_ver2 = json.dumps([{"captcha_id": captcha_id, "x_position": second_x}])
            log_http_request("POST", URL, headers=headers_ver, data=payload_ver2)
            r_ver = s.post(URL, headers=headers_ver, data=payload_ver2, timeout=12)
            log_http_response(r_ver)

    if "Captcha verified successfully" not in r_ver.text:
        return {"success": False, "error": "Slider captcha verification failed"}

    # Trigger official OTP
    headers_otp = {
        "Next-Action": OTP_ACTION,
        "Content-Type": "text/plain;charset=UTF-8",
        "User-Agent": UA,
    }
    payload_otp = json.dumps([{"email": email, "captcha_id": captcha_id}])
    log_http_request("POST", URL, headers=headers_otp, data=payload_otp)
    r_otp = s.post(URL, headers=headers_otp, data=payload_otp, timeout=12)
    log_http_response(r_otp)

    # Check for server-side hourly rate limit
    if "Достигнут почасовой лимит" in r_otp.text:
        return {
            "success": False,
            "error": "Достигнут почасовой лимит OTP для email. Подождите 1 час или используйте прямую ссылку подписки в настройках.",
        }

    if r_otp.status_code == 200:
        return {
            "success": True,
            "captcha_id": captcha_id,
            "solved_x": best_x,
            "message": f"OTP successfully sent to {email} with verified captcha!",
        }
    else:
        return {"success": False, "error": f"Failed to send OTP (HTTP {r_otp.status_code})"}


def verify_otp_code(email, code):
    s = requests.Session()
    s.headers.update({"User-Agent": UA})

    headers_sign = {
        "Next-Action": SIGN_IN_ACTION,
        "User-Agent": UA,
    }
    files = {
        "code": (None, str(code)),
        "email": (None, str(email)),
        "isHiro": (None, ""),
        "isOrder": (None, ""),
        "isAnalitics": (None, ""),
    }
    log_http_request("POST", URL, headers=headers_sign, files=files)
    r = s.post(URL, headers=headers_sign, files=files, timeout=12)
    log_http_response(r)

    if r.status_code == 200:
        cookies_dict = s.cookies.get_dict()
        session_cookie = "; ".join([f"{k}={v}" for k, v in cookies_dict.items()])

        # Fetch account subscription URL
        sub_url = None
        try:
            r_acc = s.get(ACCOUNT_URL, timeout=12)
            log_http_response(r_acc)
            m = re.search(r'https?://downloadhiro\.app/xray-subscription/[a-zA-Z0-9_-]+', r_acc.text)
            if m:
                sub_url = m.group(0)
        except Exception:
            pass

        # Save to settings.json
        save_account_settings(email, session_cookie, sub_url)

        return {
            "success": True,
            "cookies": session_cookie,
            "subscription_url": sub_url,
            "message": "Authenticated successfully!",
        }
    else:
        error_msg = f"Sign in failed with HTTP {r.status_code}"
        if "digest" in r.text:
            error_msg += f" (Server exception digest: {r.text.strip()})"
        return {"success": False, "error": error_msg}


def save_account_settings(email, cookies, sub_url=None):
    try:
        os.makedirs(os.path.dirname(SETTINGS_PATH), exist_ok=True)
        data = {}
        if os.path.exists(SETTINGS_PATH):
            try:
                with open(SETTINGS_PATH, "r", encoding="utf-8") as f:
                    data = json.load(f)
            except Exception:
                pass

        data["auth_email"] = email
        data["auth_cookies"] = cookies
        data["is_authenticated"] = True
        if sub_url:
            data["subscription_url"] = sub_url

        with open(SETTINGS_PATH, "w", encoding="utf-8") as f:
            json.dump(data, f, indent=2, ensure_ascii=False)
    except Exception as e:
        print(f"Warning: could not save settings to {SETTINGS_PATH}: {e}", file=sys.stderr)


def show_http_spec():
    if os.path.exists(HTTP_SPEC_PATH):
        with open(HTTP_SPEC_PATH, "r", encoding="utf-8") as f:
            print(f.read())
    else:
        print(f"Error: {HTTP_SPEC_PATH} not found.")


def interactive_flow():
    print("=" * 60)
    print(" HiroVPN Auto-Captcha & Authentication Tool")
    print(" (Use './src/auth_solver.py http' to view all raw .HTTP requests)")
    print("=" * 60)
    email = input("Enter your email address: ").strip()
    if not email or "@" not in email:
        print("Error: Valid email address is required.")
        return

    print(f"\n[*] Solving slider captcha automatically and requesting OTP for {email}...")
    res = solve_and_send_otp(email)
    if not res.get("success"):
        print(f"✗ Failed: {res.get('error')}")
        return

    print(f"✓ {res.get('message')}")
    print("  Check your email inbox (and Spam folder) for the 6-digit code.\n")

    code = input("Enter the 6-digit code: ").strip()
    print(f"\n[*] Verifying code {code}...")
    v_res = verify_otp_code(email, code)
    if v_res.get("success"):
        print(f"✓ {v_res.get('message')}")
        if v_res.get("subscription_url"):
            print(f"✓ Subscription URL found: {v_res.get('subscription_url')}")
        print(f"✓ Settings updated in {SETTINGS_PATH}")
        print("\nYou can now open HiroVPN and connect immediately!")
    else:
        print(f"✗ Verification failed: {v_res.get('error')}")


if __name__ == "__main__":
    # Check for --debug-http flag anywhere in args
    if "--debug-http" in sys.argv:
        DEBUG_HTTP = True
        sys.argv.remove("--debug-http")

    if len(sys.argv) == 1:
        interactive_flow()
    elif len(sys.argv) == 2:
        arg = sys.argv[1].strip()
        if arg in ["--http", "http", ".http", "requests"]:
            show_http_spec()
        elif arg in ["--help", "-h", "help"]:
            print(f"Usage:")
            print(f"  {sys.argv[0]} http") #View .HTTP specifications
            print(f"  {sys.argv[0]} [email]") #Solve captcha & send OTP
            print(f"  {sys.argv[0]} verify <email> <code> ") #Verify code & save session
            print(f"  {sys.argv[0]} --debug-http [command]") # Enable live HTTP wire trace
        elif "@" in arg:
            res = solve_and_send_otp(arg)
            print(json.dumps(res, ensure_ascii=False))
        else:
            print(json.dumps({"success": False, "error": f"Invalid argument: {arg}"}))
    elif len(sys.argv) == 3 and sys.argv[1] == "verify":
        email = sys.argv[2]
        code = input("Enter OTP code: ").strip()
        res = verify_otp_code(email, code)
        print(json.dumps(res, ensure_ascii=False))
    elif len(sys.argv) >= 4 and sys.argv[1] == "verify":
        email = sys.argv[2]
        code = sys.argv[3]
        res = verify_otp_code(email, code)
        print(json.dumps(res, ensure_ascii=False))
    elif len(sys.argv) >= 3 and "@" in sys.argv[1]:
        email = sys.argv[1]
        code = sys.argv[2]
        res = verify_otp_code(email, code)
        print(json.dumps(res, ensure_ascii=False))
    else:
        print(json.dumps({"success": False, "error": "Unknown command arguments"}))
