<div align="center">
  <img src="assets/icons/altair.png" alt="Altair App Store आइकन" width="104" height="104" />
  <h1>Altair App Store</h1>
  <p><strong>Rust और GPUI में बना एक तेज़, नेटिव Windows ऐप स्टोर और पैकेज मैनेजर।</strong></p>
  <p>एक ही GPU-त्वरित ऐप से डेस्कटॉप ऐप्स और ग्लोबल डेवलपर टूल्स खोजें, इंस्टॉल करें, अपडेट करें, व्यवस्थित रखें और बैकअप लें — बिना Electron, बिना WebView2, बिना टेलीमेट्री।</p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="नवीनतम रिलीज़ डाउनलोड करें" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Altair वेबसाइट" /></a>
  </p>
  <p>
    <a href="README.md">English</a> ·
    <a href="README.de-DE.md">Deutsch</a> ·
    <a href="README.es-ES.md">Español</a> ·
    <a href="README.fr-FR.md">Français</a> ·
    <strong>हिन्दी</strong> ·
    <a href="README.ja-JP.md">日本語</a> ·
    <a href="README.pt-BR.md">Português (BR)</a> ·
    <a href="README.zh-CN.md">简体中文</a>
  </p>
</div>

---

## प्रमुख विशेषताएँ

- **क्यूरेटेड डिस्कवर और मल्टी-सोर्स खोज** — स्वतः घूमने वाले स्टार्टर पैक (पॉज़/प्ले और डॉट इंडिकेटर सहित), हर दिन बदलने वाले 4 **आज के विशेष ऐप**, SHA-256 सत्यापित रिमोट कैटलॉग ([`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)), तेज़ SQLite FTS5 खोज, वैकल्पिक `source2.msix` इंडेक्सिंग और WinGet, Microsoft Store, Scoop, Chocolatey, GitHub Releases पर लाइव खोज।
- **विस्तृत ऐप जानकारी और इंस्टॉल विकल्प** — स्रोत, यूज़र/मशीन स्कोप, आर्किटेक्चर (`x64`/`arm64`), डायरेक्टरी, पोर्टेबल मोड और कस्टम आर्ग्स चुनें या एक साथ कई ऐप्स इंस्टॉल करें।
- **एकीकृत पसंदीदा सूची (Favorites)** — **Discover**, **Browse**, **Library** और **App Detail** में `★` से पसंदीदा ऐप सहेजें, एक क्लिक में इंस्टॉल करें और `.toml` में एक्सपोर्ट करें।
- **लाइब्रेरी, इग्नोर लिस्ट और क्लीनअप** — Windows Registry ARP और पैकेज मैनेजर ऐप्स को एक साथ दिखाता है — **इग्नोर सूची**, **डुप्लिकेट फ़ाइंडर** और **क्लीन अनइंस्टॉल** सहित।
- **सुरक्षित अपडेट सेंटर और स्मार्ट गार्ड्स** — डिफ़ॉल्ट रूप से **Notify Me**, **Review Update Plan** पूर्वावलोकन, `Microsoft.Edge` व सेफ़-अपडेटर स्किप और फ़ुलस्क्रीन/गेमिंग, मीटर्ड नेटवर्क, बैटरी सेवर व क्वाइट आवर्स गार्ड्स।
- **एक्टिविटी क्यू और लाइव टर्मिनल** — समानांतर कार्य (`1`–`5`), पॉज़/रिज़्यूम, रद्द, एडमिन रीट्राई और स्मार्ट ऑटो-स्क्रॉल टर्मिनल।
- **Windows स्टार्टअप मैनेजर** — Registry Run keys, स्टार्टअप फ़ोल्डर, शेड्यूल्ड टास्क और MSIX स्टार्टअप आइटम प्रबंधित करें।
- **Windows डीब्लोटर और गोपनीयता ऑप्टिमाइज़र** — सत्यापित TOML नियमों (`assets/debloat/*.toml`) पर आधारित 5 टैब, 3-स्तरीय सुरक्षा बैज, स्नैपशॉट, `.reg` रोलबैक और सिंगल-UAC `altair-elevator.exe`।
- **रिस्टोर पॉइंट्स और रिकवरी** — Altair के अंदर से Windows सिस्टम रिस्टोर पॉइंट्स बनाएं/हटाएं और `rstrui.exe` लॉन्च करें।
- **बैकअप, सेटिंग्स सिंक और पैक्स** — `.toml`, UniGetUI `.ubundle`, WinGet JSON और `.ps1` एक्सपोर्ट/इम्पोर्ट तथा वैकल्पिक GitHub Secret Gist सिंक।
- **कस्टमाइज़ेशन, शॉर्टकट और 8 भाषाएँ** — 6 थीम + `.toml` इम्पोर्ट, Mica/Acrylic/Solid, `Compact`/`Comfortable`/`Spacious` डेंसिटी, कमांड पैलेट (`Ctrl+K`), `Alt+Left` बैक नेविगेशन, **`Ctrl` (या कस्टम कुंजी) दबाए रखने पर ऑन-स्क्रीन शॉर्टकट ओवरले**, 15 दिन का विनम्र सोलो-डेव सहयोग अनुस्मारक (सेटिंग्स में स्थायी रूप से बंद करने योग्य) और 8 भाषाएँ।
- **लीस्ट-प्रिविलेज सुरक्षा** — सामान्य यूज़र के रूप में चलता है; केवल सिस्टम-स्तरीय कार्य `altair-elevator.exe` के माध्यम से UAC मांगते हैं। Scoop यूज़र-स्कोप इंस्टॉल कभी एडमिन नहीं मांगते। SHA-256 जाँच फ़ेल-क्लोज़्ड है।

## डाउनलोड और इंस्टॉल

नवीनतम रिलीज़ [GitHub Releases](https://github.com/dcryptoniun/AltairAppStore/releases/latest) से प्राप्त करें:

| वितरण | किसके लिए बेहतर | विवरण |
| :--- | :--- | :--- |
| **Setup Installer** (`altair-vX.Y.Z-windows-x64-setup.exe`) | अधिकांश उपयोगकर्ता | स्टार्ट मेनू, वैकल्पिक ऑटोस्टार्ट और `PATH` CLI पंजीकरण। |
| **Portable ZIP** (`altair-vX.Y.Z-windows-x64-portable.zip`) | पोर्टेबल उपयोग | `altair.portable` शामिल; डेटा `./data` और `./cache` में रहता है। |

> [!NOTE]
> रिलीज़ बाइनरी Authenticode-साइन नहीं हैं, इसलिए Windows SmartScreen चेतावनी दिखा सकता है। `SHA256SUMS.txt`, ClamAV/VirusTotal रिपोर्ट या `gh attestation verify <file> --repo dcryptoniun/AltairAppStore` से सत्यापन करें।

## समर्थित पैकेज स्रोत

- **डेस्कटॉप और स्टोर:** **WinGet**, **Microsoft Store**, **Scoop** (बिना एडमिन), **Chocolatey** (UAC), **GitHub Releases**
- **ग्लोबल डेवलपर टूल्स:** **npm**, **pipx**, **uv tool**, **.NET Global Tools**, **Cargo**, **PowerShell Gallery**, **Bun**, **pip** *(डिफ़ॉल्ट बंद)*, **vcpkg** *(डिफ़ॉल्ट बंद)*
- **केवल इन्वेंट्री:** **Windows Registry (ARP)**

## कमांड-लाइन इंटरफ़ेस (CLI)

```powershell
altair ui                                       # GUI खोलें या फ़ोकस करें
altair sync                                     # रिमोट कैटलॉग और Scoop सिंक करें
altair check                                    # पेंडिंग अपडेट जाँचें
altair list [--updates] [--source <p>] [--json] # इंस्टॉल ऐप्स / अपडेट सूची देखें
altair favorites [--export favorites.toml]      # पसंदीदा ऐप्स देखें या एक्सपोर्ट करें
altair update --all                             # सभी अपडेट हेडलेस चलाएं
altair export --format toml --out apps.toml     # एक्सपोर्ट (toml | winget-json | ps1)
altair debloat status [--json]                  # डीब्लोट स्कोर और OS बिल्ड
altair debloat plan --preset safe-recommended   # ड्राई-रन पूर्वावलोकन
altair debloat apply --preset safe-recommended  # स्नैपशॉट, लागू करें और जाँचें
altair debloat undo --latest                    # नवीनतम स्नैपशॉट रोलबैक करें
```

एग्ज़िट कोड: `0` सफलता · `1` विफल · `2` अमान्य तर्क · `3` प्रोवाइडर अनुपलब्ध · `4` आंशिक विफलता।

## सोर्स कोड से बिल्ड करें

Windows 10/11, [rustup](https://rustup.rs/), Visual Studio Build Tools (C++ और Windows SDK), तथा WinGet आवश्यक:

```powershell
git clone https://github.com/dcryptoniun/AltairAppStore.git
cd AltairAppStore
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p altair-app
```

## प्रोजेक्ट संरचना

| क्रेट | भूमिका |
| :--- | :--- |
| [`altair-core`](crates/altair-core) | डोमेन मॉडल, सेटिंग्स, थीम्स, Fluent i18n, बंडल |
| [`altair-catalog`](crates/altair-catalog) | SQLite + FTS5 कैटलॉग, `source2.msix` पार्सर, SHA-256 सिंक |
| [`altair-pm`](crates/altair-pm) | प्रोवाइडर, Registry ARP, एलिवेशन, क्लीनअप, गार्ड्स |
| [`altair-app`](crates/altair-app) | GPUI डेस्कटॉप UI, CLI (`altair.com`), ट्रे, `altair-elevator.exe` |

## योगदान, सुरक्षा और लाइसेंस

- [CONTRIBUTING.md](CONTRIBUTING.md) और [SECURITY.md](SECURITY.md) पढ़ें।
- समर्थन: [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) · [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena)।
- [MIT](LICENSE-MIT) या [Apache-2.0](LICENSE-APACHE) के तहत डुअल-लाइसेंस्ड।
