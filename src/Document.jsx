import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { formatDate, pdfUrl } from "./format";
import { Brand } from "./Logo";
import { askAssistant } from "./Assistant";

const TYPE_NAMES = { tahlil: "Tahlil", radyoloji: "Radyoloji" };

export function DocumentScreen({ documentId, backLabel, onBack }) {
  const [doc, setDoc] = useState(null);
  const [editing, setEditing] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [error, setError] = useState("");

  async function load() {
    try {
      setDoc(await invoke("get_document", { id: documentId }));
    } catch (e) {
      setError(String(e));
    }
  }

  useEffect(() => {
    load();
  }, [documentId]);

  async function remove() {
    try {
      await invoke("delete_document", { id: documentId });
      onBack();
    } catch (e) {
      setConfirmDelete(false);
      setError(String(e));
    }
  }

  return (
    <div className="app full-height">
      <header className="topbar">
        <button className="back wide" onClick={onBack}>
          ‹ {backLabel}
        </button>
        <Brand />
        <div className="topbar-spacer wide" />
      </header>

      <main className="doc-screen">
        <section className="viewer" aria-label="PDF görüntüleyici">
          <iframe src={pdfUrl(documentId)} title="Belgenin PDF'i" />
        </section>

        <aside className="side-panel">
          {error && <p className="error">{error}</p>}
          {doc && !editing && (
            <DocumentInfo doc={doc} onEdit={() => setEditing(true)} onDelete={() => setConfirmDelete(true)} />
          )}
          {doc && editing && (
            <EditForm
              doc={doc}
              onCancel={() => setEditing(false)}
              onSaved={async () => {
                setEditing(false);
                await load();
              }}
            />
          )}
        </aside>
      </main>

      {confirmDelete && doc && (
        <div className="overlay">
          <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="delete-title">
            <h2 id="delete-title">Bu {doc.tur === "tahlil" ? "tahlil" : "rapor"} silinsin mi?</h2>
            <p>
              <strong>{formatDate(doc.tarih)}</strong> tarihli {doc.tur === "tahlil" ? "tahlil" : "radyoloji raporu"} ve PDF'i kasadan
              kalıcı olarak silinir. Bu işlem geri alınamaz.
            </p>
            <div className="dialog-buttons">
              <button className="danger" onClick={remove}>
                Sil
              </button>
              <button className="secondary" onClick={() => setConfirmDelete(false)} autoFocus>
                Vazgeç
              </button>
            </div>
          </section>
        </div>
      )}
    </div>
  );
}

function DocumentInfo({ doc, onEdit, onDelete }) {
  const isScan = doc.tur === "radyoloji";
  return (
    <>
      <div className="side-title">
        <span className="type-badge">{TYPE_NAMES[doc.tur]}</span>
        <h1>{isScan && doc.baslik ? doc.baslik : formatDate(doc.tarih)}</h1>
      </div>

      <dl className="info-list">
        <InfoRow label="Kişi" value={doc.kisi_adi} />
        {isScan && <InfoRow label="Tarih" value={formatDate(doc.tarih)} />}
        <InfoRow label="Sağlık tesisi" value={doc.hastane} />
        {isScan && <InfoRow label="Bölüm" value={doc.bolum} />}
        <InfoRow label="Dosya" value={doc.dosya_adi} />
        <InfoRow label="Eklendi" value={formatDate(doc.eklenme)} />
      </dl>

      <div className="side-buttons">
        <button
          className="ask-button wide"
          onClick={() =>
            askAssistant({
              kisiId: doc.kisi_id,
              belgeId: doc.id,
              label: isScan && doc.baslik ? `${doc.baslik}, ${formatDate(doc.tarih)}` : `${TYPE_NAMES[doc.tur]}, ${formatDate(doc.tarih)}`,
            })
          }
        >
          Bu raporu asistana sor
        </button>
        <button className="secondary" onClick={onEdit}>
          Düzenle
        </button>
        <button className="danger-link" onClick={onDelete}>
          Sil
        </button>
      </div>
    </>
  );
}

function InfoRow({ label, value }) {
  if (!value) {
    return null;
  }
  return (
    <div>
      <dt>{label}</dt>
      <dd>{value}</dd>
    </div>
  );
}

function EditForm({ doc, onCancel, onSaved }) {
  const [people, setPeople] = useState([]);
  const [kisiId, setKisiId] = useState(doc.kisi_id);
  const [tur, setTur] = useState(doc.tur);
  const [tarih, setTarih] = useState(doc.tarih);
  const [hastane, setHastane] = useState(doc.hastane || "");
  const [baslik, setBaslik] = useState(doc.baslik || "");
  const [bolum, setBolum] = useState(doc.bolum || "");
  const [error, setError] = useState("");

  useEffect(() => {
    invoke("list_people").then(setPeople);
  }, []);

  async function save(event) {
    event.preventDefault();
    try {
      await invoke("update_document", { id: doc.id, kisiId: Number(kisiId), tur, tarih, baslik, hastane, bolum });
      onSaved();
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <form className="edit-form" onSubmit={save}>
      <h1>Bilgileri düzenle</h1>
      <label className="field">
        <span>Kişi</span>
        <select value={kisiId} onChange={(e) => setKisiId(e.target.value)}>
          {people.map((person) => (
            <option key={person.id} value={person.id}>
              {person.ad} {person.soyad}
            </option>
          ))}
        </select>
      </label>
      <label className="field">
        <span>Tür</span>
        <select value={tur} onChange={(e) => setTur(e.target.value)}>
          <option value="tahlil">Tahlil</option>
          <option value="radyoloji">Radyoloji</option>
        </select>
      </label>
      <label className="field">
        <span>Belge tarihi</span>
        <input type="date" value={tarih} onChange={(e) => setTarih(e.target.value)} />
      </label>
      <label className="field">
        <span>Sağlık tesisi</span>
        <input value={hastane} onChange={(e) => setHastane(e.target.value)} />
      </label>
      {tur === "radyoloji" && (
        <>
          <label className="field">
            <span>Tetkik adı</span>
            <input value={baslik} onChange={(e) => setBaslik(e.target.value)} placeholder="Örn. Akciğer grafisi" />
          </label>
          <label className="field">
            <span>Bölüm</span>
            <input value={bolum} onChange={(e) => setBolum(e.target.value)} />
          </label>
        </>
      )}
      {error && <p className="error">{error}</p>}
      <div className="side-buttons row">
        <button type="button" className="secondary" onClick={onCancel}>
          Vazgeç
        </button>
        <button className="primary" disabled={tarih === ""}>
          Kaydet
        </button>
      </div>
    </form>
  );
}
