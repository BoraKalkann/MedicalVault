import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXE = ROOT / "src-tauri" / "target" / "release" / "MedVault.exe"
GUIDE_HTML = ROOT / "dagitim" / "kilavuz.html"
BUILD = ROOT / "dagitim" / "cikti"
EDGE = Path(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")
GUIDE_NAME = "Önce Beni Oku.pdf"


def main():
    out_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else Path.home() / "Desktop"
    BUILD.mkdir(exist_ok=True)
    guide_pdf = BUILD / GUIDE_NAME

    subprocess.run(
        [
            str(EDGE),
            "--headless=new",
            "--disable-gpu",
            "--no-pdf-header-footer",
            f"--user-data-dir={BUILD / 'edge-profil'}",
            f"--print-to-pdf={guide_pdf}",
            GUIDE_HTML.as_uri(),
        ],
        check=True,
        timeout=120,
    )

    zip_path = out_dir / "MedVault.zip"
    with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as archive:
        archive.write(EXE, "MedVault/MedVault.exe")
        archive.write(guide_pdf, f"MedVault/{GUIDE_NAME}")
    print(zip_path)


main()
