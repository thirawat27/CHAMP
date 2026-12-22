/**
 * In-app user guide content (Thai and English).
 *
 * Text may contain `inline code` in backticks. Keep every topic in sync with
 * the real behaviour of the app; the guide is the only user manual.
 */

import {
  ArrowUpCircle,
  Bot,
  Boxes,
  Database,
  FileCode2,
  Folder,
  FolderTree,
  Keyboard,
  LayoutDashboard,
  LifeBuoy,
  Lock,
  LucideIcon,
  Play,
  Rocket,
  Settings2,
  ShieldCheck,
  Stethoscope,
  TerminalSquare,
} from "lucide-react";
import { SHORTCUTS } from "../utils/shortcuts";

export interface Localized {
  th: string;
  en: string;
}

export type GuideBlock =
  | { kind: "p"; text: Localized }
  | { kind: "steps"; items: Localized[] }
  | { kind: "list"; items: Localized[] }
  | { kind: "code"; label?: Localized; code: string }
  | { kind: "tip"; text: Localized }
  | { kind: "warning"; text: Localized }
  | { kind: "table"; head: Array<Localized | string>; rows: Array<Array<Localized | string>> }
  | { kind: "keys"; items: Array<{ keys: string; text: Localized }> };

export interface GuideSection {
  id: string;
  icon: LucideIcon;
  title: Localized;
  summary: Localized;
  blocks: GuideBlock[];
}

const l = (th: string, en: string): Localized => ({ th, en });

export const GUIDE_SECTIONS: GuideSection[] = [
  {
    id: "start",
    icon: Rocket,
    title: l("เริ่มต้นใช้งาน", "Getting started"),
    summary: l("CHAMP คืออะไร และติดตั้งครั้งแรกอย่างไร", "What CHAMP is and how the first setup works"),
    blocks: [
      {
        kind: "p",
        text: l(
          "CHAMP คือชุดเว็บเซิร์ฟเวอร์สำหรับพัฒนาเว็บบนเครื่องตัวเอง ประกอบด้วย Caddy (เว็บเซิร์ฟเวอร์), PHP-FPM, MySQL หรือ PostgreSQL และ phpMyAdmin หรือ Adminer ทุกอย่างติดตั้งในโฟลเดอร์ผู้ใช้ ไม่ต้องใช้สิทธิ์ Administrator และไม่แตะไฟล์ระบบ",
          "CHAMP is a local web development stack: Caddy (web server), PHP-FPM, MySQL or PostgreSQL, and phpMyAdmin or Adminer. Everything installs in your user folder, needs no administrator rights, and leaves system files alone."
        ),
      },
      {
        kind: "steps",
        items: [
          l(
            "เปิด CHAMP ครั้งแรก จะเจอหน้าตั้งค่า (Setup wizard) กด ติดตั้งชุดแนะนำ เพื่อติดตั้งทุกอย่างในคลิกเดียว หรือกด เลือกเวอร์ชันเอง",
            "Open CHAMP. The setup wizard appears; Install recommended sets everything up in one click, or press Choose versions."
          ),
          l(
            "ถ้าเลือกเอง: เลือกเวอร์ชัน PHP, ฐานข้อมูล (MySQL หรือ PostgreSQL ทำหน้าที่เดียวกัน เลือกได้ตัวเดียว) พร้อมเวอร์ชัน และตัวจัดการเว็บ (phpMyAdmin ใช้ได้กับ MySQL เท่านั้น ส่วน Adminer ใช้ได้ทั้งสองแบบ) CHAMP ตรวจเวอร์ชันจากต้นทางทุกครั้งก่อนติดตั้ง ค่าเริ่มต้นของ MySQL คือสาย LTS ล่าสุด ส่วน PHP และ PostgreSQL คือสายใหม่ล่าสุดที่ออกรุ่นแก้บัคแล้วอย่างน้อยหนึ่งครั้ง (สายที่เพิ่งออกเป็น .0 ยังเลือกเองได้)",
            "When choosing yourself, pick a PHP version, a database (MySQL or PostgreSQL fill the same role; choose one) and its version, and a web manager (phpMyAdmin works with MySQL only; Adminer works with both). CHAMP checks upstream before every install. The MySQL default is the newest LTS line; PHP and PostgreSQL default to the newest line that has had at least one patch release (a brand-new .0 line can still be picked by hand)."
          ),
          l(
            "CHAMP ตรวจ library ที่ระบบต้องมี (สำคัญบน Linux) แล้วดาวน์โหลดทุกส่วนพร้อมกัน",
            "CHAMP checks required system libraries (mainly on Linux), then downloads every component in parallel."
          ),
          l(
            "เสร็จแล้วกด เริ่มใช้งานเลย เพื่อเปิดทั้ง stack ทันที หรือไปที่แดชบอร์ดแล้วกด เริ่ม (Ctrl+S) เมื่อพร้อม",
            "When it finishes, press Start now to run the whole stack, or continue to the dashboard and press Start (Ctrl+S) when you are ready."
          ),
          l(
            "เปิด http://localhost:8080 ในเบราว์เซอร์ จะเห็นหน้าเริ่มต้นของ CHAMP ที่บอกที่อยู่โฟลเดอร์ projects และลิงก์ไปเว็บไซต์ที่มีอยู่",
            "Open http://localhost:8080 in your browser to see CHAMP's start page with your projects folder and links to your sites."
          ),
        ],
      },
      {
        kind: "tip",
        text: l(
          "ถ้าเคยติดตั้งไว้แล้ว หน้า wizard จะมีปุ่ม ใช้ของที่มีอยู่ เพื่อข้ามการดาวน์โหลด",
          "If components are already installed, the wizard offers Use existing to skip the download."
        ),
      },
    ],
  },
  {
    id: "dashboard",
    icon: LayoutDashboard,
    title: l("หน้าหลัก", "The dashboard"),
    summary: l("อ่านสถานะทั้ง stack ได้ในพริบตา", "Read the whole stack at a glance"),
    blocks: [
      {
        kind: "p",
        text: l(
          "แถบ เส้นทาง request ด้านบนแสดงทางที่ request เดินจากเบราว์เซอร์ → Caddy → PHP-FPM → ฐานข้อมูล เส้นเชื่อมจะเรืองแสงเมื่อทั้งสองฝั่งทำงาน ถ้าจุดไหนเป็นสีแดง แปลว่า request จะหยุดตรงนั้น คลิกจุดของบริการเพื่อเลื่อนไปที่การ์ดของบริการนั้น (มีปุ่มวิเคราะห์และเริ่มใหม่)",
          "The request path at the top shows how a request travels: browser → Caddy → PHP-FPM → database. A link glows when both ends are running; a red node is where requests stop. Click a service node to jump to its card (with Diagnose and Start)."
        ),
      },
      {
        kind: "table",
        head: [l("ไฟสถานะ", "Status light"), l("ความหมาย", "Meaning")],
        rows: [
          [l("เขียว", "Green"), l("ทำงานอยู่", "Running")],
          [l("เหลืองกะพริบ", "Blinking amber"), l("กำลังเริ่มหรือกำลังหยุด", "Starting or stopping")],
          [
            l("แดง", "Red"),
            l("เกิดข้อผิดพลาด กด วิเคราะห์ เพื่อดูสาเหตุ", "Error; press Diagnose to see why"),
          ],
          [l("วงกลมว่าง", "Empty ring"), l("หยุดอยู่", "Stopped")],
        ],
      },
      {
        kind: "list",
        items: [
          l(
            "การ์ดบริการแสดงพอร์ตตัวใหญ่ ที่อยู่สำหรับเชื่อมต่อ ข้อความ error ล่าสุด และปุ่มควบคุม",
            "Each service card shows its port, its connection address, the last error, and its controls."
          ),
          l(
            "ฐานข้อมูลที่ไม่ได้อยู่ใน stack ปัจจุบันจะจางลง (เช่น PostgreSQL เมื่อใช้ phpMyAdmin)",
            "The database that is not part of the current stack is dimmed (for example PostgreSQL while you use phpMyAdmin)."
          ),
          l(
            "แถบขวามี HTTPS Preview, ทางลัด และเวอร์ชันที่ติดตั้ง",
            "The right column holds HTTPS Preview, shortcuts, and installed versions."
          ),
          l(
            "แถบล่างแสดงจำนวนบริการที่ทำงาน โฟลเดอร์ข้อมูล และ CPU / RAM / เครือข่ายของเครื่อง",
            "The bottom bar shows running services, the data folder, and CPU / RAM / network usage."
          ),
        ],
      },
    ],
  },
  {
    id: "services",
    icon: Play,
    title: l("เปิด ปิด และรีสตาร์ทบริการ", "Starting and stopping services"),
    summary: l("ควบคุมทั้ง stack หรือทีละบริการ", "Control the whole stack or one service"),
    blocks: [
      {
        kind: "list",
        items: [
          l(
            "ปุ่ม เริ่ม / รีสตาร์ท / หยุด ที่แถบบนควบคุมทั้ง stack (Caddy + PHP-FPM + ฐานข้อมูลที่เลือก) รีสตาร์ทจะเริ่ม Caddy และ PHP ใหม่ (ไม่ถึงครึ่งวินาที) ส่วนฐานข้อมูลที่ทำงานอยู่จะทำงานต่อ ถ้าต้องการรีสตาร์ทฐานข้อมูลด้วย กดปุ่มรีสตาร์ทบนการ์ดของฐานข้อมูล",
            "Start / Restart / Stop in the title bar control the whole stack (Caddy + PHP-FPM + the selected database). Restart starts Caddy and PHP again (under half a second) and leaves a running database up; to restart the database too, use the restart button on its card."
          ),
          l("ปุ่มบนการ์ดควบคุมทีละบริการ", "Buttons on a card control that service only."),
          l(
            "ถ้าพอร์ตถูกใช้อยู่ CHAMP จะหาพอร์ตว่างถัดไปให้อัตโนมัติและแจ้งพอร์ตใหม่ (บันทึกไว้ใน logs/port-fallback.log)",
            "If a port is busy, CHAMP picks the next free one automatically and tells you the new port (also written to logs/port-fallback.log)."
          ),
          l(
            "การปิดหน้าต่างไม่ได้หยุดบริการ CHAMP ยังอยู่ที่ถาดระบบ ถ้าจะปิดจริงให้เลือก Quit CHAMP จากไอคอนถาดระบบ เปิด CHAMP ซ้ำจะกลับมาที่หน้าต่างเดิม ไม่เปิดตัวที่สอง (รวมถึงรุ่นพกพา)",
            "Closing the window keeps services running in the system tray. Choose Quit CHAMP from the tray icon to stop everything. Opening CHAMP again brings this window back instead of starting a second copy (a portable copy counts too)."
          ),
          l(
            "เปิด เริ่มบริการอัตโนมัติ ใน Settings ถ้าต้องการให้ stack ทำงานทันทีที่เปิด CHAMP",
            "Turn on auto-start in Settings to run the stack as soon as CHAMP opens."
          ),
        ],
      },
    ],
  },
  {
    id: "projects",
    icon: Folder,
    title: l("โปรเจกต์และเว็บไซต์", "Projects and websites"),
    summary: l("วางไฟล์ตรงไหน และเปิดที่ URL อะไร", "Where files go and which URL serves them"),
    blocks: [
      {
        kind: "p",
        text: l(
          "ทุกโฟลเดอร์ในโฟลเดอร์ projects คือหนึ่งเว็บไซต์ เปิดได้ที่ `http://localhost:8080/<ชื่อโฟลเดอร์>/` กด Ctrl+O เพื่อเปิดโฟลเดอร์ projects",
          "Every folder inside the projects folder is a website served at `http://localhost:8080/<folder>/`. Press Ctrl+O to open the projects folder."
        ),
      },
      {
        kind: "p",
        text: l(
          "การ์ด โปรเจกต์ บนหน้าหลักแสดงทุกโปรเจกต์พร้อมเฟรมเวิร์กที่ตรวจพบ ทุกงานกดครั้งเดียว: คลิกชื่อหรือปุ่มลูกศรเพื่อเปิดเว็บ (ต้องเริ่มสแต็กก่อน) ปุ่มโฟลเดอร์ ปุ่มเทอร์มินัลที่เปิดในโฟลเดอร์ของโปรเจกต์นั้น และปุ่มไฟล์ที่เปิดค่าตั้งค่าสำหรับโปรเจกต์นั้นทันที ปุ่ม โปรเจกต์ใหม่ เปิดแบบฟอร์มสร้างจากแม่แบบ เมื่อมีโปรเจกต์ตั้งแต่ 7 รายการจะมีช่องค้นหา รายการอัปเดตเองเมื่อกลับมาที่หน้าต่าง CHAMP",
          "The Projects card on the dashboard lists every project with its detected framework, each action one click away: click the name or the arrow to open the site (start the stack first), the folder button, a terminal button that opens in that project's folder, and a file button that opens that project's configuration lines directly. New project opens the template form. From 7 projects on, a search box appears. The list refreshes when you come back to the CHAMP window."
        ),
      },
      {
        kind: "p",
        text: l(
          "ทุกโฟลเดอร์ยังมีโดเมนของตัวเองที่ `http://<ชื่อโฟลเดอร์>.localhost` — CHAMP ใช้พอร์ต 80 ให้ถ้าว่างตอนเว็บเซิร์ฟเวอร์เริ่ม จึงเปิดได้โดยไม่ต้องพิมพ์พอร์ต (ถ้าพอร์ต 80 ถูกใช้อยู่ จะเป็นที่ `:<พอร์ตเว็บ>` เช่น :8080 แทน และ Linux ที่ไม่มีสิทธิ์พอร์ตต่ำจะยังใช้พอร์ตเว็บอยู่) เว็บจึงอยู่ที่รากของโดเมน ไม่ต้องต่อท้ายด้วย path ถ้าโฟลเดอร์มี `public/index.php` (เช่น Laravel, Symfony) CHAMP ใช้ `public/` เป็นรากเว็บให้เอง เบราว์เซอร์รู้จัก `.localhost` อยู่แล้ว จึงไม่ต้องแก้ไฟล์ hosts และไม่ต้องใช้สิทธิ์แอดมิน โฟลเดอร์ที่สร้างใหม่ใช้ได้ทันทีโดยไม่ต้องรีสตาร์ต และหน้า localhost:8080 จะแสดงโฟลเดอร์ใหม่ภายในไม่กี่วินาที ปิดฟีเจอร์นี้ได้ที่ Settings → ทั่วไป → โดเมนโปรเจกต์ ถ้าแอปทำงานผิดเมื่ออยู่ที่รากโดเมน เมื่อปิด โปรเจกต์จะเปิดได้ที่ `localhost:8080/<ชื่อโฟลเดอร์>/` อย่างเดียว",
          "Every folder also gets its own domain at `http://<folder>.localhost` — CHAMP serves it on port 80 when that port is free at web-server start, so it opens without typing a port (when port 80 is taken it stays at `:<web port>`, e.g. :8080; Linux without low-port rights keeps the web port). The site sits at the root of its origin instead of under a path. When the folder has `public/index.php` (Laravel, Symfony), CHAMP serves `public/` as the web root. Browsers already resolve `.localhost`, so there is no hosts file to edit and no administrator rights to grant, and a new folder works at once without a restart; the localhost:8080 page lists it within a few seconds. Turn this off in Settings → General → Project domains if an app misbehaves at the root of its own domain; projects then open only at `localhost:8080/<folder>/`."
        ),
      },
      {
        kind: "code",
        label: l("ตัวอย่างโครงสร้าง", "Example layout"),
        code: "projects/\n  shop/\n    index.php        → http://shop.localhost/\n                       http://localhost:8080/shop/\n  blog/\n    index.html       → http://blog.localhost/\n  api/\n    public/index.php → http://api.localhost/",
      },
      {
        kind: "warning",
        text: l(
          "โดเมนใช้ได้กับชื่อโฟลเดอร์ที่มีแค่ตัวอักษรอังกฤษ ตัวเลข และ - เท่านั้น (เช่น `my-shop` ใช้ได้ `my_shop` หรือ `ร้านค้า` ใช้ไม่ได้ แต่ยังเปิดผ่าน `localhost:8080/<ชื่อโฟลเดอร์>/` ได้) Chrome, Edge และ Firefox รู้จัก `.localhost` เอง แต่ Safari และโค้ดฝั่งเซิร์ฟเวอร์บน Windows อาจไม่รู้จัก",
          "A domain needs a folder name made of English letters, digits, and hyphens (`my-shop` works; `my_shop` or a Thai name does not, but still opens at `localhost:8080/<folder>/`). Chrome, Edge, and Firefox resolve `.localhost` themselves; Safari and server-side code on Windows may not."
        ),
      },
      {
        kind: "tip",
        text: l(
          "หน้า http://localhost:8080/ แสดงรายการเว็บไซต์ทุกโฟลเดอร์ที่มี index.html หรือ index.php ถ้าอยากให้หน้าแรกเป็นเว็บของคุณเอง ให้วาง index.html หรือ index.php ไว้ในโฟลเดอร์ projects โดยตรง หน้านี้จะถูกแทนที่ทันที",
          "http://localhost:8080/ lists every folder that has an index.html or index.php. To make the root your own site, put an index.html or index.php directly in the projects folder; it replaces the start page immediately."
        ),
      },
      {
        kind: "p",
        text: l(
          "CHAMP แปลงกฎ .htaccess ที่ใช้บ่อย (rewrite ไป index.php รวม $1 และ [QSA], DirectoryIndex, ErrorDocument, URL ไม่มี .php, Deny from all, ไฟล์ที่ห้ามใน <Files>/<FilesMatch> และ RewriteRule [F]) เป็นกฎของ Caddy ให้อัตโนมัติ เฟรมเวิร์กส่วนใหญ่จึงใช้ได้ทันที เมื่อแก้หรือเพิ่ม .htaccess เว็บเซิร์ฟเวอร์จะโหลดกฎใหม่เองภายในไม่กี่วินาที",
          "CHAMP converts common .htaccess rules (front-controller rewrites to index.php including $1 and [QSA], DirectoryIndex, ErrorDocument, extensionless .php URLs, Deny from all, files forbidden in <Files>/<FilesMatch>, and RewriteRule [F]) into Caddy rules, so most frameworks work as they are. When an .htaccess is added or changed, the web server reloads its rules by itself within seconds."
        ),
      },
      {
        kind: "steps",
        items: [
          l(
            "WordPress: แตกไฟล์ไว้ที่ projects/wordpress",
            "WordPress: extract it to projects/wordpress."
          ),
          l(
            "เปิด phpMyAdmin (Ctrl+D) แล้วสร้างฐานข้อมูล เช่น wordpress",
            "Open phpMyAdmin (Ctrl+D) and create a database such as wordpress."
          ),
          l(
            "เปิด http://localhost:8080/wordpress/ แล้วกรอก host `127.0.0.1:3306` ผู้ใช้ `root` รหัสผ่านว่าง",
            "Open http://localhost:8080/wordpress/ and enter host `127.0.0.1:3306`, user `root`, and an empty password."
          ),
        ],
      },
      {
        kind: "tip",
        text: l(
          "Laravel: เปิดที่ `http://<โปรเจกต์>.localhost` (หรือ `:<พอร์ตเว็บ>` ถ้าพอร์ต 80 ไม่ว่าง) แล้วตั้ง `APP_URL` เป็น URL นี้ และ `DB_HOST=127.0.0.1` ใน .env",
          "Laravel: open `http://<project>.localhost` (or `:<web port>` when port 80 is taken), set `APP_URL` to that URL, and set `DB_HOST=127.0.0.1` in .env."
        ),
      },
    ],
  },
  {
    id: "databases",
    icon: Database,
    title: l("ฐานข้อมูล", "Databases"),
    summary: l(
      "ข้อมูลเชื่อมต่อ MySQL / PostgreSQL และการ import",
      "MySQL / PostgreSQL credentials and imports"
    ),
    blocks: [
      {
        kind: "table",
        head: [l("ค่า", "Setting"), "MySQL", "PostgreSQL"],
        rows: [
          [l("Host", "Host"), "127.0.0.1", "127.0.0.1"],
          [l("พอร์ต", "Port"), "3306", "5432"],
          [l("ผู้ใช้", "User"), "root", "postgres"],
          [
            l("รหัสผ่าน", "Password"),
            l("(ว่าง)", "(empty)"),
            l("(ว่าง, trust เฉพาะในเครื่อง)", "(empty, local trust)"),
          ],
          [l("เครื่องมือเว็บ", "Web tool"), "/phpmyadmin, /adminer", "/adminer"],
        ],
      },
      {
        kind: "p",
        text: l(
          "สลับฐานข้อมูล (MySQL | PostgreSQL) และตัวจัดการเว็บ (phpMyAdmin | Adminer) ได้จากการ์ดฐานข้อมูลบนหน้าหลักหรือใน Settings phpMyAdmin ใช้ได้กับ MySQL เท่านั้น ถ้าเลือก PostgreSQL จะมีแค่ Adminer ให้เลือก ถ้าตัวที่เลือกยังไม่ได้ติดตั้ง CHAMP จะดาวน์โหลดให้ เมื่อเปิดจากเครื่องนี้ ทั้ง phpMyAdmin และ Adminer จะล็อกอินเป็น root ให้อัตโนมัติโดยไม่ต้องกรอกบัญชีหรือรหัสผ่าน (ไม่ทำงานผ่าน HTTPS Preview)",
          "Switch the database (MySQL | PostgreSQL) and the web manager (phpMyAdmin | Adminer) from the database card on the dashboard or in Settings. phpMyAdmin works with MySQL only, so PostgreSQL offers Adminer alone. CHAMP downloads the selected one if it is missing. Opened from this computer, phpMyAdmin and Adminer both sign in as root automatically, with no user or password to type (not through HTTPS Preview)."
        ),
      },
      {
        kind: "code",
        label: l("เชื่อมต่อจาก PHP (PDO)", "Connect from PHP (PDO)"),
        code: "$mysql = new PDO('mysql:host=127.0.0.1;port=3306;dbname=app;charset=utf8mb4', 'root', '');\n$pgsql = new PDO('pgsql:host=127.0.0.1;port=5432;dbname=app', 'postgres', '');",
      },
      {
        kind: "warning",
        text: l(
          "ใช้ `127.0.0.1` แทน `localhost` เสมอ บน macOS/Linux คำว่า localhost จะทำให้ PHP ไปหาไฟล์ socket แทน TCP แล้วเชื่อมต่อไม่ได้",
          "Always use `127.0.0.1` instead of `localhost`. On macOS/Linux, localhost makes PHP look for a socket file instead of TCP and the connection fails."
        ),
      },
      {
        kind: "code",
        label: l(
          "Import ไฟล์ใหญ่ผ่าน Terminal (Ctrl+T)",
          "Import a large dump from the terminal (Ctrl+T)"
        ),
        code: "mysql -h 127.0.0.1 -P 3306 -u root app < dump.sql\npsql -h 127.0.0.1 -p 5432 -U postgres app < dump.sql",
      },
    ],
  },
  {
    id: "php",
    icon: FileCode2,
    title: l("เวอร์ชัน PHP", "PHP versions"),
    summary: l("ติดตั้ง อัปเดต และสลับ PHP", "Install, update, and switch PHP"),
    blocks: [
      {
        kind: "p",
        text: l(
          "CHAMP ดึงรายการ PHP จาก php.net และ windows.php.net โดยตรง จึงได้ patch ล่าสุดของแต่ละสาขาเสมอ (เช่น 8.5.x) บน Windows ไฟล์ทุกตัวถูกตรวจ SHA-256 ก่อนติดตั้ง สาขาที่หมดการดูแลแล้วยังเลือกได้สำหรับโปรเจกต์เก่าแต่จะติดป้าย EOL",
          "CHAMP reads PHP releases straight from php.net and windows.php.net, so each branch (for example 8.5.x) always installs its newest patch release. On Windows every download is checked against its SHA-256. Unsupported branches stay available for legacy projects and are marked EOL."
        ),
      },
      {
        kind: "steps",
        items: [
          l("เปิด Settings → PHP แล้วเลือกเวอร์ชัน", "Open Settings → PHP and choose a version."),
          l(
            "กด ติดตั้งที่เลือก (การติดตั้งไม่เปลี่ยน PHP ที่ใช้อยู่)",
            "Press Install selected (installing does not change the active PHP)."
          ),
          l(
            "กด สลับ PHP เพื่อใช้เวอร์ชันนั้น CHAMP จะรีสตาร์ท PHP-FPM และ Caddy ให้",
            "Press Switch PHP to use it. CHAMP restarts PHP-FPM and Caddy for you."
          ),
        ],
      },
      {
        kind: "p",
        text: l(
          "เมื่อ PHP ที่ใช้อยู่มี patch ใหม่ หน้าหลักจะขึ้น PHP 8.5.7 → 8.5.12 พร้อมปุ่ม อัปเดต CHAMP จะหยุด PHP ชั่วคราว ติดตั้งเวอร์ชันใหม่ แล้วเปิดกลับให้",
          "When the active PHP has a newer patch release, the dashboard shows PHP 8.5.7 → 8.5.12 with an Update button. CHAMP pauses PHP, installs the new build, and starts it again."
        ),
      },
      {
        kind: "p",
        text: l(
          "ส่วนขยาย PHP: เปิด Settings → ส่วนขยาย PHP จะเห็นทุกไฟล์ในโฟลเดอร์ ext ของ PHP ที่ใช้อยู่ พร้อมสวิตช์เปิด/ปิด บันทึกทันทีแยกตามเวอร์ชัน PHP แล้ว CHAMP รีสตาร์ต PHP ให้ gd, fileinfo, zip, intl และ exif เปิดไว้ตั้งแต่แรกเพราะ Laravel, WordPress และ Composer ใช้แทบทุกโปรเจกต์",
          "PHP extensions: Settings → PHP Extensions lists every file in the active PHP's ext folder with a switch. It is saved at once, per PHP version, and CHAMP restarts PHP. gd, fileinfo, zip, intl, and exif are on from the start because Laravel, WordPress, and Composer need them in almost every project."
        ),
      },
      {
        kind: "tip",
        text: l(
          "php.ini ถูกสร้างใหม่ทุกครั้งที่เริ่ม PHP (memory_limit 256M, upload 100M, max_execution_time 300) อย่าแก้ไฟล์นั้น ให้ใส่ค่าของคุณเองใน `config/php-user.ini` ซึ่ง CHAMP ไม่เขียนทับและโหลดต่อท้ายเสมอ (ค่าในไฟล์นี้ชนะ) แล้วรีสตาร์ต PHP บรรทัดที่เผลอเพิ่มใน php.ini จะถูกย้ายไปให้เองตอนเริ่มครั้งถัดไป คำสั่ง `php` และ `composer` ใช้ ini ชุดเดียวกับเว็บไซต์",
          "php.ini is regenerated every time PHP starts (memory_limit 256M, uploads 100M, max_execution_time 300), so do not edit it. Put your own values in `config/php-user.ini`: CHAMP never overwrites it and always loads it last (its values win). Restart PHP after editing. Lines added to php.ini by mistake are moved there on the next start. The `php` and `composer` commands use the same ini as the website."
        ),
      },
      {
        kind: "steps",
        items: [
          l(
            "ดีบักทีละขั้นด้วย Xdebug (Windows): ดูเวอร์ชันและชนิด TS/NTS ของ PHP ด้วยคำสั่ง `php -v` ใน Terminal (`Ctrl T`)",
            "Step debugging with Xdebug (Windows): check the PHP version and TS/NTS build with `php -v` in the terminal (`Ctrl T`)."
          ),
          l(
            "ดาวน์โหลดไฟล์ DLL ที่ตรงกันจาก xdebug.org/download (เวอร์ชัน PHP, TS หรือ NTS, x64) แล้ววางในโฟลเดอร์ ext ที่แสดงใน Settings → PHP",
            "Download the matching DLL from xdebug.org/download (PHP version, TS or NTS, x64) and put it in the ext folder shown in Settings → PHP."
          ),
          l(
            "เปิด Settings → PHP → Xdebug (บันทึกทันที CHAMP รีสตาร์ท PHP ให้)",
            "Turn on Settings → PHP → Xdebug (saved at once; CHAMP restarts PHP)."
          ),
          l(
            "ใน VS Code ติดตั้งส่วนขยาย PHP Debug แล้วกด Run → Start Debugging (Listen for Xdebug, พอร์ต 9003) ตั้ง breakpoint ในโค้ด",
            "In VS Code install the PHP Debug extension, then Run → Start Debugging (Listen for Xdebug, port 9003) and set a breakpoint."
          ),
          l(
            "เปิดหน้าเว็บโดยเติม `?XDEBUG_TRIGGER=1` ท้าย URL (หรือใช้ส่วนขยายเบราว์เซอร์ Xdebug Helper) โค้ดจะหยุดที่ breakpoint สำหรับคำสั่ง CLI ใช้ `set XDEBUG_TRIGGER=1` ก่อนรัน",
            "Open the page with `?XDEBUG_TRIGGER=1` at the end of the URL (or use the Xdebug Helper browser extension) and it stops at the breakpoint. For CLI commands run `set XDEBUG_TRIGGER=1` first."
          ),
        ],
      },
      {
        kind: "warning",
        text: l(
          "PHP ของ CHAMP บน macOS/Linux เป็นแบบ static จึงโหลด Xdebug ไม่ได้ ปิด Xdebug เมื่อไม่ใช้ เพื่อให้หน้าเว็บเร็วเหมือนเดิม",
          "CHAMP's PHP on macOS/Linux is a static build and cannot load Xdebug. Turn Xdebug off when you are not debugging so pages stay fast."
        ),
      },
    ],
  },
  {
    id: "terminal",
    icon: TerminalSquare,
    title: l("Terminal", "Terminal"),
    summary: l("คำสั่ง php / mysql / psql พร้อมใช้", "php, mysql, and psql ready to use"),
    blocks: [
      {
        kind: "p",
        text: l(
          "กด Ctrl+T หรือ ทางลัด → Terminal จะเปิดหน้าต่างคำสั่งในโฟลเดอร์ projects โดยใส่โฟลเดอร์ของ PHP, MySQL และ PostgreSQL ไว้ใน PATH แล้ว",
          "Press Ctrl+T or Shortcuts → Terminal to open a terminal in the projects folder with PHP, MySQL, and PostgreSQL on PATH."
        ),
      },
      {
        kind: "code",
        code: "php -v\nphp -S 127.0.0.1:8000        # PHP built-in server\nmysql -h 127.0.0.1 -u root\npsql -h 127.0.0.1 -U postgres",
      },
      {
        kind: "tip",
        text: l(
          "Composer ไม่ได้ติดมากับ CHAMP ติดตั้งได้จากเว็บ getcomposer.org แล้วใช้ PHP ของ CHAMP รัน",
          "Composer is not bundled. Install it from getcomposer.org; it runs with CHAMP's PHP."
        ),
      },
    ],
  },
  {
    id: "https",
    icon: ShieldCheck,
    title: l("HTTPS Preview", "HTTPS Preview"),
    summary: l("ลิงก์ HTTPS สาธารณะชั่วคราวสำหรับทดสอบ", "A temporary public HTTPS link for testing"),
    blocks: [
      {
        kind: "p",
        text: l(
          "HTTPS Preview ใช้ ngrok สร้างลิงก์ `https://….ngrok-free.app` ที่ชี้มาที่เว็บในเครื่อง เหมาะกับทดสอบบนมือถือ ส่งให้ลูกค้าดู หรือทดสอบ webhook",
          "HTTPS Preview uses ngrok to create an `https://….ngrok-free.app` link to your local site. Use it to test on a phone, show a client, or receive webhooks."
        ),
      },
      {
        kind: "steps",
        items: [
          l(
            "ครั้งแรก สมัครบัญชี ngrok ฟรี คัดลอก authtoken แล้ววางในช่อง ngrok authtoken ของ HTTPS Preview แล้วกด บันทึก",
            "The first time, sign up for a free ngrok account, copy your authtoken, paste it into the ngrok authtoken field in HTTPS Preview, and press Save."
          ),
          l(
            "กด เริ่ม HTTPS (CHAMP จะเปิด stack ให้ถ้ายังไม่ได้เปิด)",
            "Press Start HTTPS (CHAMP starts the stack first if needed)."
          ),
          l(
            "รอจนตรวจโดเมนเสร็จ ปุ่ม เปิด และ คัดลอก จะขึ้นเมื่อลิงก์ใช้งานได้จริง",
            "Wait for the domain check. Open and Copy appear once the link really works."
          ),
          l(
            "กด หยุด HTTPS เมื่อใช้เสร็จ บัญชีฟรีของ ngrok ให้โดเมนประจำบัญชี และผู้เข้าชมผ่านเบราว์เซอร์จะเห็นหน้าเตือนของ ngrok หนึ่งครั้งก่อนเข้าเว็บ",
            "Press Stop HTTPS when you are done. A free ngrok account gets one domain of its own, and browser visitors see an ngrok warning page once before your site."
          ),
        ],
      },
      {
        kind: "tip",
        text: l(
          "ถ้าบัญชี ngrok ของคุณมีโดเมน reserved (Static Domain) ให้วางโดเมนนั้นในช่อง โดเมนคงที่ ของการ์ด HTTPS Preview — CHAMP จะเปิด tunnel ที่โดเมนเดิมทุกครั้ง ลิงก์จึงไม่เปลี่ยนทุกครั้งที่เริ่ม และไม่ต้องรัน ngrok แยกในเทอร์มินัล",
          "If your ngrok account has a reserved domain (Static Domain), paste it into the Static domain field on the HTTPS Preview card — CHAMP opens the tunnel on that same domain every start, so the link never changes and you do not need to run ngrok yourself in a terminal."
        ),
      },
      {
        kind: "tip",
        text: l(
          "เว็บเซิร์ฟเวอร์ของ CHAMP รับการเชื่อมต่อจากเครื่องนี้เท่านั้น อุปกรณ์อื่นในเครือข่ายเข้าไม่ได้ HTTPS Preview คือวิธีให้คนอื่นหรืออุปกรณ์อื่นเปิดเว็บของคุณ",
          "CHAMP's web server accepts connections from this computer only, so other devices on your network cannot reach it. HTTPS Preview is the way to show your site to other people or devices."
        ),
      },
      {
        kind: "tip",
        text: l(
          "ลิงก์โปรเจกต์บนหน้าแรกของ CHAMP เป็น path สัมพัทธ์ จึงเปิดผ่านโดเมน ngrok ต่อได้โดยไม่กระโดดกลับมาที่ localhost และแอปที่สร้าง redirect จาก host ของ request จะอยู่บนโดเมน ngrok เช่นกัน ถ้าแอปยังพากลับ localhost อยู่ ให้ตรวจว่า APP_URL หรือค่า base URL ของเฟรมเวิร์กตั้งค้างไว้เป็น localhost หรือไม่",
          "The project links on CHAMP's start page are relative paths, so they keep working on the ngrok domain instead of jumping back to localhost, and an app that builds redirects from the request host stays on the ngrok domain too. If your app still sends you back to localhost, check whether its APP_URL or framework base URL is pinned to localhost."
        ),
      },
      {
        kind: "warning",
        text: l(
          "ทุกคนที่มีลิงก์เข้าเว็บในเครื่องคุณได้ อย่าเปิดทิ้งไว้ และอย่าใช้กับข้อมูลจริง phpMyAdmin/Adminer ถูกปิดกั้นผ่านลิงก์นี้โดยตั้งใจ ให้เปิดจากเครื่องนี้ที่ localhost เท่านั้น",
          "Anyone with the link can reach your local site. Do not leave it running or use it with real data. phpMyAdmin/Adminer are blocked over this link by design; open them on this computer through localhost."
        ),
      },
    ],
  },
  {
    id: "addons",
    icon: Boxes,
    title: l(
      "บริการเสริม ค่าตั้งค่าโปรเจกต์ และงานเบื้องหลัง",
      "Add-on services, project configuration, and background tasks"
    ),
    summary: l(
      "แคช คิว ดักอีเมล ค้นหา เรียลไทม์ ที่เก็บไฟล์ S3 บริการของคุณเอง และ queue worker ใช้ได้ทุกเฟรมเวิร์ก",
      "Cache, queues, mail catcher, search, realtime, S3 storage, your own services, and queue workers for any framework"
    ),
    blocks: [
      {
        kind: "p",
        text: l(
          "บริการเสริมเป็นตัวเลือก ไม่ติดตั้งมาให้ตั้งแต่แรก เปิดหน้าต่างบริการเสริมด้วย `Ctrl E` (หรือ บริการเสริม ในแถบทางลัด) หน้าต่างมี 5 แท็บ: บริการ (การ์ดของแต่ละบริการ พร้อมสวิตช์ เริ่มพร้อมสแต็ก และการ์ด เพิ่มบริการ), ค่าตั้งค่าสำหรับโปรเจกต์, งานเบื้องหลังของโปรเจกต์, โปรเจกต์ใหม่ และ สำรองฐานข้อมูล CHAMP จำแท็บล่าสุดไว้ให้ การเปลี่ยนแปลงบันทึกทันทีโดยไม่ต้องกด บันทึก ทุกตัวรับการเชื่อมต่อจากเครื่องนี้ (127.0.0.1) เท่านั้น",
          "Add-ons are optional and not installed up front. Open the Add-on services window with `Ctrl E` (or Add-ons in the shortcuts rail). It has five tabs: Services (a card per service with a Start with the stack switch, plus an Add service card), Project configuration, Project background tasks, New project, and Database backups. CHAMP remembers the last tab. Changes are saved at once, without Save. Every add-on accepts connections from this computer (127.0.0.1) only."
        ),
      },
      {
        kind: "table",
        head: [l("บริการ", "Service"), l("ใช้ทำอะไร", "Use it for"), l("พอร์ตเริ่มต้น", "Default port")],
        rows: [
          ["Redis", l("แคช คิว (queue) และเซสชัน", "Cache, queues, and sessions"), "6379"],
          [
            "Mailpit",
            l(
              "ดักอีเมลที่แอปส่ง ดูได้ในกล่องจดหมายบนเว็บ ไม่ส่งออกจริง",
              "Catches mail your app sends and shows it in a web inbox; nothing is really sent"
            ),
            l("SMTP 1025, เว็บ 8025", "SMTP 1025, web 8025"),
          ],
          [
            "Meilisearch",
            l(
              "ระบบค้นหาข้อความแบบเร็ว พิมพ์ผิดก็ยังเจอ ใช้กับ Laravel Scout มีหน้าทดลองค้นหาบนเว็บ",
              "Fast, typo-tolerant search for Laravel Scout, with a search preview in the browser"
            ),
            "7700",
          ],
          [
            "Centrifugo",
            l(
              "เรียลไทม์ผ่าน WebSocket (แจ้งเตือนสด แชต) โหมดพัฒนาไม่ต้องใช้ token รับการเชื่อมต่อจากหน้าเว็บบน localhost และ *.localhost เท่านั้น มีหน้าผู้ดูแลบนเว็บ",
              "Realtime over WebSocket (live updates, chat); development mode needs no tokens and accepts pages on localhost and *.localhost only, with an admin web UI"
            ),
            "8000",
          ],
          [
            "RustFS (S3)",
            l(
              "ที่เก็บไฟล์แบบ S3 สำหรับอัปโหลดไฟล์ เข้าคอนโซลด้วย rustfsadmin / rustfsadmin (ยังไม่มีรุ่นสำหรับ Mac Intel)",
              "S3-compatible storage for uploads; console login rustfsadmin / rustfsadmin (no Intel Mac build)"
            ),
            l("API 9100, คอนโซล 9101", "API 9100, console 9101"),
          ],
        ],
      },
      {
        kind: "steps",
        items: [
          l(
            "กด ติดตั้ง ที่บริการที่ต้องการ CHAMP ดาวน์โหลดรุ่นล่าสุดจาก GitHub และตรวจ SHA-256 ก่อนติดตั้ง เมื่อมีรุ่นใหม่กว่าที่ติดตั้งไว้ จะมีปุ่ม อัปเดตเป็น ให้กด",
            "Press Install on the add-on you want. CHAMP downloads the newest release from GitHub and checks its SHA-256 before installing it. When a newer release is out, an Update to button appears."
          ),
          l(
            "ติ๊ก เริ่มพร้อมสแต็ก ตัวที่ติ๊กไว้จะเริ่มและหยุดพร้อมปุ่ม เริ่มทั้งหมด / หยุดทั้งหมด หรือกด เริ่ม เพื่อเปิดตัวเดียว",
            "Tick Start with the stack. Ticked add-ons start and stop with Start all / Stop all, or press Start to run one on its own."
          ),
          l(
            "ที่ ค่าตั้งค่าสำหรับโปรเจกต์ เลือกโปรเจกต์ CHAMP จะตรวจเฟรมเวิร์กให้ (Laravel, Symfony, WordPress, CodeIgniter, CakePHP, Slim, Yii และอื่นๆ) แล้วคัดลอกบรรทัดที่ได้ไปใส่ในไฟล์ที่บอกไว้ เลือกเฟรมเวิร์กอื่นได้ รวมถึงแบบ DSN ทั่วไป",
            "Under Project configuration, pick a project. CHAMP detects its framework (Laravel, Symfony, WordPress, CodeIgniter, CakePHP, Slim, Yii, and more); copy the lines into the file shown. You can pick another framework, including a generic DSN form."
          ),
          l(
            "สำหรับ Mailpit กด เปิดกล่องจดหมาย (หรือ `Ctrl M`) เพื่อดูอีเมลที่จับได้",
            "For Mailpit, press Open inbox (or `Ctrl M`) to see the caught messages."
          ),
          l(
            "สำหรับ Meilisearch กด เปิดหน้าทดลองค้นหา เพื่อดูข้อมูลที่ index ไว้และลองค้นหา",
            "For Meilisearch, press Open search preview to browse the indexed data and try searches."
          ),
        ],
      },
      {
        kind: "code",
        label: l(
          "PHP ทั่วไป: ใช้ตัวแปรที่ CHAMP ตั้งให้ ไม่ต้องมี .env",
          "Plain PHP: use the variables CHAMP sets, no .env needed"
        ),
        code: "$redisPort = getenv('CHAMP_REDIS_PORT');\n$s3 = getenv('CHAMP_S3_ENDPOINT');\n$api = getenv('CHAMP_CENTRIFUGO_API_URL');",
      },
      {
        kind: "tip",
        text: l(
          "เมื่อเปิด Mailpit ฟังก์ชัน `mail()` ของ PHP จะส่งเข้า Mailpit อัตโนมัติ (CHAMP ตั้งค่า php.ini และรีสตาร์ท PHP ให้) แพ็กเกจที่เฟรมเวิร์กต้องติดตั้ง เช่น `predis/predis` หรือ `laravel/scout` จะแสดงใต้บรรทัดค่าตั้งค่า",
          "With Mailpit on, PHP's `mail()` goes to Mailpit automatically (CHAMP sets php.ini and restarts PHP for you). Packages a framework needs, such as `predis/predis` or `laravel/scout`, are listed under the configuration lines."
        ),
      },
      {
        kind: "p",
        text: l(
          "บริการของคุณเอง: กด เพิ่มบริการ ใส่ตำแหน่งโปรแกรม พอร์ต และอาร์กิวเมนต์ (`{port}` และ `{data_dir}` จะถูกแทนที่) เช่น Valkey หรือ Redis เวอร์ชันอื่น CHAMP จะเปิด/ปิดพร้อมสแต็กและรอพอร์ตให้ แต่ไม่ดาวน์โหลดหรือตรวจสอบโปรแกรม จึงติดป้าย ผู้ใช้ดูแลเอง",
          "Your own services: press Add service and enter the program path, port, and arguments (`{port}` and `{data_dir}` are filled in), for example Valkey or another Redis version. CHAMP starts and stops it with the stack and waits for its port, but never downloads or verifies the program, so it is labeled User-managed."
        ),
      },
      {
        kind: "p",
        text: l(
          "งานเบื้องหลังของโปรเจกต์: คำสั่ง PHP ที่ทำงานค้าง เช่น `artisan queue:work` หรือ `bin/console messenger:consume` รันด้วย PHP ของ CHAMP ในโฟลเดอร์โปรเจกต์ (คำแรกต้องเป็นไฟล์ในโปรเจกต์) เริ่มพร้อมสแต็กได้และหยุดพร้อมสแต็กเสมอ log อยู่ที่ `logs/worker-<id>.log`",
          "Project background tasks: long-running PHP commands such as `artisan queue:work` or `bin/console messenger:consume`, run with CHAMP's PHP in the project folder (the first word must be a file in the project). They can start with the stack and always stop with it; logs go to `logs/worker-<id>.log`."
        ),
      },
      {
        kind: "p",
        text: l(
          "โปรเจกต์ใหม่ (Quick app): ตั้งชื่อ (ตัวพิมพ์เล็ก ตัวเลข หรือ -) แล้วเลือกแม่แบบ: Blank, Laravel, Symfony, CodeIgniter 4, CakePHP, Slim, WordPress หรือแพ็กเกจ Composer ที่พิมพ์เอง (vendor/package) แม่แบบเฟรมเวิร์กใช้ `composer create-project` ครั้งแรก CHAMP ดาวน์โหลด Composer และตรวจ SHA-256 ให้ หลังจากนั้นพิมพ์ `composer` ในเทอร์มินัลของ CHAMP (`Ctrl T`) ได้ WordPress ดาวน์โหลดรุ่นล่าสุดจาก wordpress.org และตรวจ SHA-1 ที่ WordPress ประกาศไว้ ถ้าติ๊ก สร้างฐานข้อมูล และฐานข้อมูลกำลังทำงาน CHAMP จะสร้างฐานข้อมูลชื่อเดียวกัน (ขีด - เปลี่ยนเป็น _) และใส่ค่าลง `.env` ของ Laravel หรือ `wp-config.php` ของ WordPress ให้ ความคืบหน้าแสดงในหน้าต่างและเก็บที่ `logs/quick-app.log` ถ้า stack ยังไม่ทำงาน แท็บนี้มีปุ่มเริ่มให้กดได้เลย",
          "New project (Quick app): type a name (lowercase letters, digits, or -) and pick a template: Blank, Laravel, Symfony, CodeIgniter 4, CakePHP, Slim, WordPress, or any Composer package you type (vendor/package). Framework templates use `composer create-project`; the first one downloads Composer and checks its SHA-256, and after that `composer` works in CHAMP's terminal (`Ctrl T`). WordPress downloads the latest release from wordpress.org and checks the SHA-1 WordPress publishes. With Create a database ticked and the database running, CHAMP creates a database with the same name (- becomes _) and writes it into Laravel's `.env` or WordPress's `wp-config.php`. Progress shows in the window and is kept in `logs/quick-app.log`. When the stack is stopped, this tab has a button to start it."
        ),
      },
      {
        kind: "p",
        text: l(
          "สำรองฐานข้อมูล: เลือกฐานข้อมูลหนึ่งหรือ ทุกฐานข้อมูล แล้วกด สำรองตอนนี้ CHAMP ใช้ `mysqldump` / `pg_dump` ที่มากับฐานข้อมูลเขียนไฟล์ `.sql` ลงโฟลเดอร์ `backups` ในโฟลเดอร์ข้อมูลของ CHAMP เปิด สำรองอัตโนมัติ เพื่อสำรองทุกฐานข้อมูลตามรอบชั่วโมงที่ตั้งไว้ขณะฐานข้อมูลทำงาน ไฟล์อัตโนมัติอยู่ใน `backups/auto` และเก็บไว้เฉพาะไฟล์ล่าสุดตามจำนวนที่ตั้ง ไฟล์ที่สำรองเองไม่ถูกลบอัตโนมัติ log อยู่ที่ `logs/database-backup.log` ถ้าการสำรองอัตโนมัติครั้งล่าสุดล้มเหลว แท็บนี้จะบอกไว้",
          "Database backups: pick one database or All databases and press Back up now. CHAMP writes a `.sql` file with the `mysqldump` / `pg_dump` that ship with the database into the `backups` folder in CHAMP's data folder. Turn on Automatic backups to dump every database on the hour interval you set while the database runs; those files go to `backups/auto` and only the newest ones (the number you set) are kept. If the last automatic run failed for a database, this tab says so. Backups you make yourself are never deleted automatically. The log is `logs/database-backup.log`."
        ),
      },
      {
        kind: "warning",
        text: l(
          "กู้คืน จะเขียนทับฐานข้อมูลปลายทาง (ค่าเริ่มต้นคือฐานข้อมูลเดิมของไฟล์ เปลี่ยนชื่อได้ก่อนยืนยัน) ถ้าฐานข้อมูลนั้นมีอยู่แล้ว CHAMP จะสำรองข้อมูลเดิมไว้ก่อนเสมอ ไฟล์ของ MySQL กู้คืนลง PostgreSQL ไม่ได้ และกลับกัน AI agent สำรองและดูรายการได้ แต่กู้คืนหรือลบไม่ได้",
          "Restore overwrites the target database (by default the one the file came from; you can change the name before confirming). If that database exists, CHAMP always backs up its current data first. A MySQL file cannot be restored into PostgreSQL, or the other way round. AI agents can make and list backups but never restore or delete one."
        ),
      },
      {
        kind: "warning",
        text: l(
          "บน macOS และ Linux CHAMP ดาวน์โหลด Redis ให้ไม่ได้ ให้ติดตั้งด้วย `brew install redis` หรือตัวจัดการแพ็กเกจของระบบ แล้ว CHAMP จะใช้ตัวนั้นเอง ถ้าพอร์ตถูกโปรแกรมอื่นใช้อยู่ CHAMP จะแจ้งแทนการย้ายพอร์ตเอง เพราะ .env ของโปรเจกต์ระบุพอร์ตไว้",
          "On macOS and Linux CHAMP cannot download Redis; install it with `brew install redis` or your package manager and CHAMP uses it. When a port is taken by another program, CHAMP reports it instead of moving to another port, because your project's .env names the port."
        ),
      },
    ],
  },
  {
    id: "doctor",
    icon: Stethoscope,
    title: l("Log Doctor", "Log Doctor"),
    summary: l("บอกสาเหตุที่บริการล้ม พร้อมวิธีแก้", "Explains why a service failed and how to fix it"),
    blocks: [
      {
        kind: "p",
        text: l(
          "เมื่อการ์ดบริการเป็นสีแดง กด วิเคราะห์ (หรือ ทางลัด → Log Doctor) CHAMP จะอ่าน log ล่าสุด เทียบกับคลังปัญหาที่รู้จักกว่า 25 แบบ แล้วแสดงสาเหตุ ขั้นตอนแก้ บรรทัด log ที่เป็นหลักฐาน และปุ่มแก้ด่วน เช่น เปิด Settings หรือ Start PHP-FPM",
          "When a card turns red, press Diagnose (or Shortcuts → Log Doctor). CHAMP reads the latest logs, compares them with more than 25 known problems, and shows the cause, fix steps, the matching log line, and a quick action such as Open Settings or Start PHP-FPM."
        ),
      },
      {
        kind: "table",
        head: [l("ป้าย", "Badge"), l("ความหมาย", "Meaning")],
        rows: [
          [
            l("error ที่รู้จัก", "Known error"),
            l(
              "ข้อความ error ตรงกับปัญหาที่รู้จักทุกตัวอักษร",
              "The log matches a known error message exactly"
            ),
          ],
          [
            l("AI วิเคราะห์", "AI match"),
            l(
              "โมเดล AI จับความหมายได้ว่าใกล้เคียงปัญหานี้",
              "The AI model recognised a reworded description of this problem"
            ),
          ],
        ],
      },
      {
        kind: "p",
        text: l(
          "โมเดล AI (potion-base-8M ประมาณ 8 ล้านพารามิเตอร์ 30 MB) ดาวน์โหลดอัตโนมัติเมื่อเปิด CHAMP ครั้งแรก ทำงานออฟไลน์ทั้งหมด ไม่มีข้อมูลออกจากเครื่อง ถ้าไม่ต้องการ ลบได้ใน Settings แล้วระบบจะไม่ดาวน์โหลดกลับมาเอง (เปิดใช้อีกครั้งได้จากหน้า Log Doctor หรือ Settings) ไม่มีโมเดลก็ยังตรวจ error ที่รู้จักได้ตามปกติ",
          "The AI model (potion-base-8M, about 8 million parameters, 30 MB) downloads automatically the first time CHAMP opens. It runs fully offline and nothing leaves your computer. Remove it in Settings if you do not want it and CHAMP will not download it again (turn it back on from Log Doctor or Settings); without it, known errors are still recognised."
        ),
      },
    ],
  },
  {
    id: "agent",
    icon: Bot,
    title: l("AI Agent Connector (MCP)", "AI agent connector (MCP)"),
    summary: l(
      "ให้ AI coding agent ทุกค่ายใช้ CHAMP ผ่าน MCP (Claude, Qwen, Gemini, iFlow, CodeBuddy, Cursor, Trae, Windsurf และอื่นๆ)",
      "Let any AI coding agent use CHAMP over MCP (Claude, Qwen, Gemini, iFlow, CodeBuddy, Cursor, Trae, Windsurf, and more)"
    ),
    blocks: [
      {
        kind: "p",
        text: l(
          "CHAMP มี MCP server ในตัว เมื่อเปิด AI coding agent จะรู้พอร์ตฐานข้อมูล URL และโฟลเดอร์ ตรวจเฟรมเวิร์กของโปรเจกต์และได้ค่าตั้งค่าตามแบบของเฟรมเวิร์กนั้น ดูโครงสร้างตาราง อ่านอีเมลที่ Mailpit ดักไว้ (พร้อมลิงก์ยืนยัน) อ่าน log ใช้ Log Doctor สร้างฐานข้อมูล เปิด/ปิดบริการและบริการเสริม สลับเวอร์ชัน PHP เปิด Xdebug และเปิด HTTPS Preview ได้เอง และยังมี resources กับ prompts สำเร็จรูปให้ด้วย",
          "CHAMP includes an MCP server. Once on, AI coding agents can learn your database ports, URLs, and folders, detect a project's framework and get configuration in its convention, inspect table structure, read mail Mailpit caught (with its verification links), read logs, run Log Doctor, create databases, start or stop services and add-ons, switch PHP versions, turn on Xdebug, and open HTTPS Preview. It also offers resources and ready-made prompts."
        ),
      },
      {
        kind: "steps",
        items: [
          l("Settings → AI Agent Connector → เปิด", "Settings → AI agent connector → turn it on."),
          l(
            "1. เลือกโปรแกรม AI ที่ใช้จากรายการแบบจัดหมวด (CLI / IDE / Desktop / อื่นๆ) — รองรับ Claude Code, Qwen Code, Gemini CLI, iFlow, CodeBuddy, Codex, Cursor, VS Code, Trae, Windsurf, Cline, Zed และ Claude Desktop ถ้าโปรแกรมของคุณไม่มีในรายการ ให้เลือก Generic JSON",
            "1. Pick your AI tool from the grouped list (CLI / IDE / Desktop / other) — Claude Code, Qwen Code, Gemini CLI, iFlow, CodeBuddy, Codex, Cursor, VS Code, Trae, Windsurf, Cline, Zed, and Claude Desktop are covered. If yours is not listed, choose Generic JSON."
          ),
          l(
            "2. กด คัดลอก แล้วรันใน terminal หรือวางในไฟล์ที่บอกไว้ จากนั้นเปิดโปรแกรม AI ใหม่",
            "2. Press Copy, then run it in a terminal or paste it into the file shown, and restart the AI tool."
          ),
          l(
            "3. กด ทดสอบการเชื่อมต่อ ถ้าผ่านจะเห็นจำนวน tools ที่ agent ใช้ได้",
            "3. Press Test connection. On success it lists the tools agents can use."
          ),
          l(
            'ถาม agent ได้เลย เช่น "สร้างฐานข้อมูล my_app แล้วต่อ Laravel ให้หน่อย" หรือ "ทำไม MySQL เปิดไม่ขึ้น"',
            'Ask the agent, for example "create a my_app database and connect my Laravel app" or "why won\'t MySQL start?"'
          ),
        ],
      },
      {
        kind: "tip",
        text: l(
          "ตรวจว่าต่อติดจริง: CLI ใช้คำสั่ง list ของแต่ละตัว (claude mcp list, gemini mcp list, iflow mcp list, codex mcp list) หรือ /mcp ใน Qwen Code; IDE ดูสถานะในแผง MCP ของ settings; ถ้าขึ้น 401 ให้คัดลอก snippet ใหม่ (token เปลี่ยนเมื่อสร้างใหม่) ถ้า 403 แปลว่า client ส่ง Origin แบบเบราว์เซอร์ ซึ่ง CHAMP ปฏิเสธ",
          "Verify the connection really works: CLIs have a list command (claude mcp list, gemini mcp list, iflow mcp list, codex mcp list) or /mcp in Qwen Code; IDEs show status in their settings MCP panel. A 401 means copy the snippet again (the token changes when regenerated); a 403 means the client sent a browser-style Origin header, which CHAMP refuses."
        ),
      },
      {
        kind: "code",
        label: l("ตัวอย่างคำสั่ง Claude Code", "Claude Code command"),
        code: 'claude mcp add --transport http --scope user champ http://127.0.0.1:47823/mcp --header "Authorization: Bearer <token>"',
      },
      {
        kind: "table",
        head: [l("เครื่องมือ", "Tool"), l("ทำอะไร", "What it does")],
        rows: [
          [
            "get_status",
            l("สถานะ พอร์ต และ error ของทุกบริการ", "State, port, and error of every service"),
          ],
          [
            "get_environment",
            l(
              "ข้อมูลเชื่อมต่อฐานข้อมูล URL โฟลเดอร์ และเวอร์ชัน",
              "Database credentials, URLs, folders, and versions"
            ),
          ],
          [
            "list_projects",
            l("รายชื่อโปรเจกต์พร้อม URL และเฟรมเวิร์ก", "Projects with their URLs and frameworks"),
          ],
          [
            "get_project / get_env_profiles",
            l(
              "ตรวจเฟรมเวิร์ก เวอร์ชัน PHP ที่ต้องใช้ และให้ค่าตั้งค่าพร้อมใช้ (Laravel, Symfony, WordPress, CodeIgniter, CakePHP, DSN, getenv)",
              "Detect the framework and required PHP, with ready configuration (Laravel, Symfony, WordPress, CodeIgniter, CakePHP, DSN, getenv)"
            ),
          ],
          [
            "list_tables / describe_table",
            l("ดูตารางและคอลัมน์ (อ่านอย่างเดียว)", "Tables and columns (read-only)"),
          ],
          [
            "list_backups / backup_database",
            l(
              "ดูไฟล์สำรอง และสำรองฐานข้อมูลก่อน migration ที่เสี่ยง (กู้คืนได้เฉพาะคุณใน CHAMP)",
              "List backups, and back up a database before a risky migration (only you restore, in CHAMP)"
            ),
          ],
          ["get_addons / read_addon_log", l("สถานะและ log ของบริการเสริม", "Add-on status and logs")],
          [
            "list_mail / read_mail",
            l(
              "อ่านอีเมลที่ Mailpit ดักไว้ พร้อมลิงก์ในอีเมล",
              "Read mail Mailpit caught, with the links inside"
            ),
          ],
          [
            "get_php_info / list_workers",
            l(
              "ส่วนขยายและค่า php.ini ของ PHP และงานเบื้องหลัง",
              "PHP extensions and ini values, and background tasks"
            ),
          ],
          [
            "start/stop_addon, set_addon_enabled, switch_php_version, set_xdebug, start/stop_worker",
            l(
              "ควบคุมบริการเสริม PHP Xdebug และงานเบื้องหลังที่คุณสร้างไว้ (ปิดในโหมดอ่านอย่างเดียว)",
              "Control add-ons, PHP, Xdebug, and the background tasks you defined (disabled in read-only mode)"
            ),
          ],
          [
            "get_settings / check_ports / list_php_versions / get_system_info",
            l(
              "ค่าที่บันทึกไว้ สถานะพอร์ต (ว่าง ใช้โดย CHAMP หรือโปรแกรมอื่นใช้อยู่) PHP ที่มี และข้อมูลเครื่อง",
              "Saved settings, port state (free, used by CHAMP, or taken), available PHP, and system info"
            ),
          ],
          [
            "update_settings, install_php_version, switch_database_engine/tool, install_addon, set_addon_port",
            l(
              "ทำได้ทุกอย่างเหมือนหน้า Settings: เปลี่ยนพอร์ต ติดตั้ง PHP สลับฐานข้อมูลและเครื่องมือ ติดตั้งและย้ายพอร์ตบริการเสริม (ปิดในโหมดอ่านอย่างเดียว) ยกเว้นการสร้างบริการของคุณเอง งานเบื้องหลัง และ ngrok authtoken ที่ผู้ใช้ทำเอง",
              "Everything the Settings window does: change ports, install PHP, switch database and tool, install and move add-ons (disabled in read-only mode). Custom add-ons, background tasks, and the ngrok authtoken stay with the user."
            ),
          ],
          ["read_logs", l("อ่าน log ล่าสุดของบริการ", "Recent log lines of a service")],
          ["diagnose_service", l("รัน Log Doctor", "Run Log Doctor")],
          ["list_databases", l("รายชื่อฐานข้อมูลบน MySQL/PostgreSQL", "Databases on MySQL/PostgreSQL")],
          [
            "get_https_preview",
            l("สถานะและ URL ของ HTTPS Preview", "HTTPS Preview status and URL"),
          ],
          [
            "start/stop/restart_*",
            l(
              "ควบคุมบริการ (ปิดได้ด้วยโหมดอ่านอย่างเดียว)",
              "Control services (disabled in read-only mode)"
            ),
          ],
          [
            "create_database",
            l(
              "สร้างฐานข้อมูลเปล่า ไม่ลบหรือเขียนทับของเดิม (ปิดในโหมดอ่านอย่างเดียว)",
              "Create an empty database; never drops or overwrites (disabled in read-only mode)"
            ),
          ],
          [
            "start/stop_https_preview",
            l(
              "เปิด/ปิด URL สาธารณะผ่าน ngrok (ปิดในโหมดอ่านอย่างเดียว)",
              "Open or close the public ngrok URL (disabled in read-only mode)"
            ),
          ],
        ],
      },
      {
        kind: "warning",
        text: l(
          "server ฟังเฉพาะ 127.0.0.1 ต้องมี token และไม่รับ request จากหน้าเว็บ token อยู่ในคำสั่งที่คัดลอก ถ้าหลุดให้กด สร้าง token ใหม่ ทุกครั้งที่ agent สั่งงานจะมีแจ้งเตือนในหน้าหลัก",
          "The server listens on 127.0.0.1 only, requires the token, and refuses requests from web pages. Copied commands contain the token; create a new one if it leaks. Every agent action shows a notification on the dashboard."
        ),
      },
    ],
  },
  {
    id: "updates",
    icon: ArrowUpCircle,
    title: l("อัปเดตโปรแกรม", "Updating CHAMP"),
    summary: l("อัปเดตตัวเองจาก GitHub อย่างปลอดภัย", "Safe self-updates from GitHub"),
    blocks: [
      {
        kind: "list",
        items: [
          l(
            "CHAMP ตรวจ GitHub Releases วันละครั้งตอนเปิดโปรแกรม (ปิดได้ใน Settings → อัปเดต)",
            "CHAMP checks GitHub Releases once a day at startup (turn this off in Settings → Updates)."
          ),
          l(
            "เมื่อมีเวอร์ชันใหม่ แถบด้านบนจะขึ้น กด ติดตั้งและรีสตาร์ท บริการทั้งหมดจะหยุดระหว่างติดตั้ง",
            "When a release is available a banner appears. Choose Install and restart; all services stop during the install."
          ),
          l(
            "ตัวติดตั้งทุกไฟล์ต้องมีลายเซ็นจาก key ของ CHAMP ไฟล์ที่ถูกแก้ไขจะติดตั้งไม่ได้",
            "Every installer must be signed with CHAMP's release key; tampered files are refused."
          ),
          l(
            "กด ตรวจหาอัปเดต ใน Settings เพื่อตรวจทันที",
            "Use Check for updates in Settings to check right away."
          ),
        ],
      },
    ],
  },
  {
    id: "settings",
    icon: Settings2,
    title: l("การตั้งค่า", "Settings"),
    summary: l("พอร์ต เครื่องมือ และพฤติกรรมของแอป", "Ports, tools, and app behaviour"),
    blocks: [
      {
        kind: "p",
        text: l(
          "เปิดด้วย `Ctrl ,` เมนูด้านซ้ายแบ่งเป็นหมวด: ทั่วไป, พอร์ต, PHP, ฐานข้อมูล, บริการเสริม และ AI และ Log Doctor แต่ละครั้งแสดงทีละหมวดจึงไม่ต้องเลื่อนยาว CHAMP จำหมวดล่าสุดไว้ให้ ปุ่ม บันทึก ใช้กับค่าที่แก้ในทุกหมวด ส่วนบริการเสริม Xdebug และ AI Agent Connector บันทึกทันที",
          "Open it with `Ctrl ,`. The menu on the left splits it into categories: General, Ports, PHP, Database, Add-on services, and AI and Log Doctor. Only one category shows at a time, so there is no long scrolling, and CHAMP remembers the last one. Save applies to changes in every category; add-ons, Xdebug, and the AI agent connector save at once."
        ),
      },
      {
        kind: "list",
        items: [
          l(
            "พอร์ต: เปลี่ยนพอร์ตของแต่ละบริการ กด ตรวจสอบพอร์ต เพื่อดูว่าว่างไหม (พอร์ตที่ CHAMP เองใช้อยู่นับว่าใช้ได้) พอร์ตต้องไม่ซ้ำกัน (ปุ่ม เปิด Settings ใน Log Doctor พามาที่หมวดนี้เลย)",
            "Ports: change each service's port and use Check ports to see which are free (a port CHAMP itself is using counts as available). Ports must be unique. (Open Settings in Log Doctor lands here.)"
          ),
          l(
            "เวอร์ชัน PHP และเครื่องมือฐานข้อมูล: ดูหัวข้อ PHP และ ฐานข้อมูล",
            "PHP versions and database tool: see the PHP and Databases topics."
          ),
          l(
            "บริการเสริม: ติดตั้ง เปิดใช้ และตั้งพอร์ตของ Redis, Mailpit, Meilisearch, Centrifugo, RustFS และบริการของคุณเอง บันทึกทันทีโดยไม่ต้องกด บันทึก ดูหัวข้อ บริการเสริม",
            "Add-on services: install, enable, and set ports for Redis, Mailpit, Meilisearch, Centrifugo, RustFS, and your own services. Saved at once, without Save; see the Add-on services topic."
          ),
          l(
            "Xdebug: เปิด/ปิดได้ที่ส่วน PHP (บันทึกทันที) ต้องมีไฟล์ Xdebug ที่ตรงกับ PHP ในโฟลเดอร์ ext ก่อน (Windows) PHP ของ CHAMP บน macOS/Linux โหลด Xdebug ไม่ได้",
            "Xdebug: turn it on or off in the PHP section (saved at once). It needs the Xdebug file matching this PHP in its ext folder first (Windows); CHAMP's PHP on macOS/Linux cannot load Xdebug."
          ),
          l(
            "Log Doctor AI, AI Agent Connector และ อัปเดต: ดูหัวข้อของแต่ละส่วน",
            "Log Doctor AI, AI agent connector, and Updates: see their topics."
          ),
          l("เสียงเอฟเฟกต์และการเริ่มบริการอัตโนมัติ", "Sound effects and auto-start."),
          l(
            "ภาษา: สลับ TH / EN ที่มุมขวาบนได้ทุกเมื่อ",
            "Language: switch TH / EN at the top right at any time."
          ),
        ],
      },
      {
        kind: "tip",
        text: l(
          "การเปลี่ยนในหน้า Settings จะมีผลเมื่อกด บันทึก ถ้า stack ทำงานอยู่ CHAMP จะรีสตาร์ทให้ด้วยพอร์ตใหม่ ถ้าบันทึกแล้วแต่บริการเปิดไม่ขึ้น หน้าต่างจะยังเปิดอยู่และบอกสาเหตุ",
          "Settings changes apply when you press Save. If the stack is running, CHAMP restarts it on the new ports. When the settings were saved but a service did not start again, the window stays open and says why."
        ),
      },
    ],
  },
  {
    id: "shortcuts",
    icon: Keyboard,
    title: l("คีย์ลัด", "Keyboard shortcuts"),
    summary: l("ทำงานได้ทุกภาษาของแป้นพิมพ์", "Work in any keyboard layout"),
    blocks: [
      {
        kind: "keys",
        items: [
          { keys: `Ctrl ${SHORTCUTS.start.key}`, text: l("เริ่ม stack", "Start the stack") },
          {
            keys: `Ctrl ${SHORTCUTS.restart.key}`,
            text: l("รีสตาร์ทเว็บเซิร์ฟเวอร์และ PHP", "Restart the web server and PHP"),
          },
          { keys: `Ctrl ${SHORTCUTS.stop.key}`, text: l("หยุด stack", "Stop the stack") },
          { keys: `Ctrl ${SHORTCUTS.website.key}`, text: l("เปิดเว็บไซต์", "Open the website") },
          {
            keys: `Ctrl ${SHORTCUTS.database.key}`,
            text: l("เปิด phpMyAdmin / Adminer", "Open phpMyAdmin / Adminer"),
          },
          {
            keys: `Ctrl ${SHORTCUTS.projects.key}`,
            text: l("เปิดโฟลเดอร์ projects", "Open the projects folder"),
          },
          {
            keys: `Ctrl ${SHORTCUTS.logs.key}`,
            text: l("เปิดโฟลเดอร์ logs", "Open the logs folder"),
          },
          { keys: `Ctrl ${SHORTCUTS.terminal.key}`, text: l("เปิด Terminal", "Open a terminal") },
          {
            keys: `Ctrl ${SHORTCUTS.settings.key}`,
            text: l("เปิด/ปิด Settings", "Toggle Settings"),
          },
          {
            keys: `Ctrl ${SHORTCUTS.addons.key}`,
            text: l("เปิดบริการเสริม", "Open Add-on services"),
          },
          {
            keys: `Ctrl ${SHORTCUTS.mailInbox.key}`,
            text: l("เปิดกล่องจดหมาย Mailpit", "Open the Mailpit inbox"),
          },
          { keys: "F1", text: l("เปิดคู่มือนี้", "Open this guide") },
          { keys: "?", text: l("แสดงคีย์ลัด", "Show shortcuts") },
          { keys: "Esc", text: l("ปิดหน้าต่างหรือแจ้งเตือน", "Close a dialog or notification") },
        ],
      },
      {
        kind: "tip",
        text: l(
          "บน macOS ใช้ ⌘ แทน Ctrl ขณะพิมพ์ในช่องข้อความหรือเปิดหน้าต่างอื่นอยู่ คีย์ลัดของ stack จะไม่ทำงาน และ Ctrl X ยังใช้ตัดข้อความได้ตามปกติ",
          "On macOS use ⌘ instead of Ctrl. While you type in a field or another dialog is open, stack shortcuts do nothing, and Ctrl X still cuts text as usual."
        ),
      },
    ],
  },
  {
    id: "folders",
    icon: FolderTree,
    title: l("โฟลเดอร์ข้อมูลและโหมดพกพา", "Data folders and portable mode"),
    summary: l("ไฟล์อยู่ที่ไหน และย้ายไปใช้ที่อื่นอย่างไร", "Where files live and how to move them"),
    blocks: [
      {
        kind: "table",
        head: [l("โฟลเดอร์", "Folder"), l("เก็บอะไร", "Contents")],
        rows: [
          ["projects/", l("เว็บไซต์ของคุณ", "Your websites")],
          ["mysql/data/, postgresql/data/", l("ข้อมูลฐานข้อมูล", "Database files")],
          ["logs/", l("log ของทุกบริการ", "Service logs")],
          [
            "config/",
            l(
              "settings.json และไฟล์ตั้งค่าที่ CHAMP สร้างขึ้น",
              "settings.json and the configuration files CHAMP generates"
            ),
          ],
          ["runtime/", l("โปรแกรม Caddy, PHP, ฐานข้อมูล", "Caddy, PHP, and database binaries")],
          [
            "models/",
            l("โมเดล AI ของ Log Doctor (ถ้าติดตั้ง)", "Log Doctor AI model (when installed)"),
          ],
        ],
      },
      {
        kind: "p",
        text: l(
          "ค่าเริ่มต้นอยู่ที่ %LOCALAPPDATA%\\CHAMP (Windows) หรือโฟลเดอร์ข้อมูลผู้ใช้ของระบบ ดูที่อยู่จริงได้ที่แถบล่าง",
          "By default data lives in %LOCALAPPDATA%\\CHAMP (Windows) or the system's user data folder; the bottom bar shows the exact path."
        ),
      },
      {
        kind: "list",
        items: [
          l(
            "โหมดพกพา: บน Windows ดาวน์โหลดไฟล์ `CHAMP_<เวอร์ชัน>_x64_portable.zip` จากหน้า Release แตกไฟล์ไว้ที่ไหนก็ได้ (เช่น แฟลชไดรฟ์) แล้วเปิด CHAMP.exe ข้อมูลทั้งหมดจะอยู่ในโฟลเดอร์ data ข้างกัน (หรือวางไฟล์ชื่อ `champ-portable` ไว้ข้างตัวโปรแกรมเอง) รุ่นพกพาไม่ติดตั้งอัปเดตเอง เมื่อมีรุ่นใหม่ CHAMP จะเปิดหน้า Release ให้ดาวน์โหลด zip ใหม่แล้วแทนที่ CHAMP.exe โดยเก็บโฟลเดอร์ data ไว้",
            "Portable mode: on Windows, download `CHAMP_<version>_x64_portable.zip` from the release page, unzip it anywhere (a USB drive works), and run CHAMP.exe; all data lives in the data folder beside it (or put a file named `champ-portable` next to the app yourself). A portable copy does not install updates: when a new version is out, CHAMP opens the release page so you can download the new zip and replace CHAMP.exe, keeping the data folder."
          ),
          l(
            "หรือกำหนดเองด้วยตัวแปร `CHAMP_DATA_DIR`",
            "Or choose a folder with the `CHAMP_DATA_DIR` environment variable."
          ),
          l(
            "ต้องการติดตั้งใหม่ทั้งหมด: กด Ctrl+Shift+D → Reset Installation (ลบเฉพาะ runtime ไม่ลบ projects และข้อมูลฐานข้อมูล)",
            "To reinstall from scratch: press Ctrl+Shift+D → Reset installation (removes runtime only; projects and database data stay)."
          ),
        ],
      },
    ],
  },
  {
    id: "troubleshooting",
    icon: LifeBuoy,
    title: l("แก้ปัญหาที่พบบ่อย", "Troubleshooting"),
    summary: l("อาการที่เจอบ่อยและวิธีแก้เร็ว", "Common symptoms and quick fixes"),
    blocks: [
      {
        kind: "table",
        head: [l("อาการ", "Symptom"), l("วิธีแก้", "Fix")],
        rows: [
          [
            l("บริการเป็นสีแดง", "A service is red"),
            l(
              "กด วิเคราะห์ บนการ์ดเพื่อให้ Log Doctor บอกสาเหตุ",
              "Press Diagnose on the card and follow Log Doctor"
            ),
          ],
          [
            l("พอร์ตถูกใช้", "Port already in use"),
            l(
              "เปลี่ยนพอร์ตใน Settings หรือปิด XAMPP/IIS/MySQL ที่ติดตั้งในระบบ",
              "Change the port in Settings or stop XAMPP / IIS / a system MySQL"
            ),
          ],
          [
            l("PHP ไม่ขึ้น โค้ด -1073741515", "PHP exits with -1073741515"),
            l(
              "ติดตั้ง Microsoft Visual C++ Redistributable x64",
              "Install the Microsoft Visual C++ Redistributable x64"
            ),
          ],
          [
            l("เว็บขึ้น 502 Bad Gateway", "502 Bad Gateway"),
            l(
              "PHP-FPM ไม่ทำงาน กด Start ที่การ์ด PHP-FPM",
              "PHP-FPM is not running; start it from its card"
            ),
          ],
          [
            l("MySQL ไม่ขึ้นหลังไฟดับ", "MySQL fails after a power cut"),
            l(
              "สำรองโฟลเดอร์ mysql/data ก่อน แล้วดูวิธีใน Log Doctor",
              "Back up mysql/data first, then follow Log Doctor"
            ),
          ],
          [
            l("macOS ไม่ยอมเปิดไฟล์", "macOS blocks a binary"),
            l(
              "รัน `xattr -dr com.apple.quarantine` กับโฟลเดอร์ runtime",
              "Run `xattr -dr com.apple.quarantine` on the runtime folder"
            ),
          ],
          [
            l("Linux ขาด library", "Missing Linux library"),
            l(
              "ติดตั้งตามคำสั่งที่ wizard หรือ Log Doctor แนะนำ",
              "Install what the wizard or Log Doctor lists"
            ),
          ],
        ],
      },
      {
        kind: "tip",
        text: l(
          "log ทุกไฟล์อยู่ในโฟลเดอร์ logs (Ctrl+L) ถ้าต้องการแจ้งปัญหา แนบไฟล์ log ที่เกี่ยวข้องไปที่ GitHub ของโปรเจกต์",
          "All logs are in the logs folder (Ctrl+L). When reporting a problem, attach the relevant log to an issue on the project's GitHub."
        ),
      },
    ],
  },
  {
    id: "security",
    icon: Lock,
    title: l("ความปลอดภัยและประสิทธิภาพ", "Security and performance"),
    summary: l(
      "CHAMP ปกป้องเครื่องคุณและใช้ทรัพยากรอย่างไร",
      "How CHAMP protects your machine and saves resources"
    ),
    blocks: [
      {
        kind: "list",
        items: [
          l(
            "ทุกบริการฟังเฉพาะในเครื่อง (127.0.0.1) ยกเว้นตอนเปิด HTTPS Preview เอง",
            "Every service listens locally (127.0.0.1) unless you start HTTPS Preview yourself."
          ),
          l(
            "แอปเปิดได้เฉพาะโฟลเดอร์ใน CHAMP และลิงก์ http(s) เท่านั้น",
            "The app can only open folders inside CHAMP and http(s) links."
          ),
          l(
            "อัปเดตต้องมีลายเซ็น และ PHP บน Windows ถูกตรวจ SHA-256",
            "Updates must be signed, and PHP downloads on Windows are checked against SHA-256."
          ),
          l("ไม่มีการเก็บสถิติหรือส่งข้อมูลการใช้งาน", "No telemetry or usage data is collected."),
          l(
            "ตัวเลข CPU/RAM อัปเดตทุก 2.5 วินาทีและหยุดเมื่อซ่อนหน้าต่าง บริการทำงานเป็นโปรเซสแยกและหยุดได้ทันที",
            "CPU/RAM stats refresh every 2.5 seconds and pause when the window is hidden. Services run as separate processes you can stop at any time."
          ),
        ],
      },
    ],
  },
];
