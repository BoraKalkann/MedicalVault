import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { DocumentScreen } from "./Document";
import { AVATAR_COLORS, formatDate, initials } from "./format";
import { chartData, summary as chartSummary } from "./chart";
import { ValueChart } from "./ValueChart";
import { Brand } from "./Logo";
import { askAssistant } from "./Assistant";

const MARK_START = "\u0002";
const MARK_END = "\u0003";

export function PeopleScreen({ onOpenPerson, onChangePin, onOpenAssistantSettings }) {
  const [people, setPeople] = useState(null);
  const [adding, setAdding] = useState(false);

  async function load() {
    setPeople(await invoke("list_people"));
  }

  useEffect(() => {
    load();
  }, []);

  if (people === null) {
    return null;
  }

  if (people.length === 0 || adding) {
    return (
      <div className="app">
        <header className="topbar">
          <Brand />
        </header>
        <AddPersonForm
          first={people.length === 0}
          onCancel={() => setAdding(false)}
          onAdded={async () => {
            setAdding(false);
            await load();
          }}
        />
      </div>
    );
  }

  return (
    <div className="app">
      <header className="topbar">
        <Brand />
        <div className="topbar-links">
          <button className="link" onClick={onOpenAssistantSettings}>
            Asistan ayarları
          </button>
          <button className="link" onClick={onChangePin}>
            PIN'i değiştir
          </button>
        </div>
      </header>
      <main className="page">
        <div className="page-title">
          <h1>Kimin belgelerine bakacaksınız?</h1>
          <p className="subtitle">Bir kişiye tıklayın.</p>
        </div>
        <div className="people-grid">
          {people.map((person, index) => (
            <button key={person.id} className="person-card" onClick={() => onOpenPerson(person, index)}>
              <div className="avatar large" style={AVATAR_COLORS[index % AVATAR_COLORS.length]}>
                {initials(person)}
              </div>
              <div className="person-name">
                {person.ad} {person.soyad}
              </div>
              <div className="person-counts">
                {person.tahlil_sayisi} tahlil · {person.radyoloji_sayisi} radyoloji
              </div>
            </button>
          ))}
          <button className="person-card add" onClick={() => setAdding(true)}>
            <div className="avatar large plus">+</div>
            <div className="person-name">Kişi ekle</div>
          </button>
        </div>
      </main>
    </div>
  );
}

function AddPersonForm({ first, onAdded, onCancel }) {
  const [ad, setAd] = useState("");
  const [soyad, setSoyad] = useState("");
  const [error, setError] = useState("");

  async function save(event) {
    event.preventDefault();
    try {
      await invoke("add_person", { ad, soyad });
      onAdded();
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <main className="screen">
      <h1>{first ? "İlk kişiyi ekleyin" : "Kişi ekle"}</h1>
      <p className="subtitle">Tahlil ve raporlarını saklayacağınız aile üyesi. Adını e-Nabız'daki gibi yazın.</p>
      <form className="person-form" onSubmit={save}>
        <label>
          Ad
          <input value={ad} onChange={(e) => setAd(e.target.value)} placeholder="Örn. Ahmet" autoFocus />
        </label>
        <label>
          Soyad
          <input value={soyad} onChange={(e) => setSoyad(e.target.value)} placeholder="Örn. Kaya" />
        </label>
        {error && <p className="error">{error}</p>}
        <button className="primary wide" disabled={ad.trim() === "" || soyad.trim() === ""}>
          Kişiyi ekle
        </button>
        {!first && (
          <button type="button" className="link" onClick={onCancel}>
            Vazgeç
          </button>
        )}
      </form>
    </main>
  );
}

export function PersonScreen({ person, colorIndex, onBack, onPersonChanged, onPersonDeleted }) {
  const [editingPerson, setEditingPerson] = useState(false);
  const [deletingPerson, setDeletingPerson] = useState(false);
  const [tab, setTab] = useState("tahlil");
  const [labs, setLabs] = useState([]);
  const [scans, setScans] = useState([]);
  const [newIds, setNewIds] = useState([]);
  const [busy, setBusy] = useState(false);
  const [dragging, setDragging] = useState(false);
  const [queue, setQueue] = useState([]);
  const [summary, setSummary] = useState(null);
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState(null);
  const [openDocumentId, setOpenDocumentId] = useState(null);
  const busyRef = useRef(false);
  const openDocumentRef = useRef(null);

  async function loadDocuments() {
    setLabs(await invoke("list_documents", { kisiId: person.id, tur: "tahlil" }));
    setScans(await invoke("list_documents", { kisiId: person.id, tur: "radyoloji" }));
  }

  useEffect(() => {
    loadDocuments();
  }, []);

  useEffect(() => {
    const unlistenPromise = getCurrentWebview().onDragDropEvent((event) => {
      const type = event.payload.type;
      if (type === "enter" || type === "over") {
        setDragging(true);
      } else if (type === "leave") {
        setDragging(false);
      } else if (type === "drop") {
        setDragging(false);
        if (openDocumentRef.current === null) {
          importFiles(event.payload.paths);
        }
      }
    });
    return () => {
      unlistenPromise.then((unlisten) => unlisten());
    };
  }, []);

  useEffect(() => {
    if (query.trim() === "") {
      setHits(null);
      return;
    }
    let outdated = false;
    const timer = setTimeout(async () => {
      const found = await search();
      if (!outdated) {
        setHits(found);
      }
    }, 250);
    return () => {
      outdated = true;
      clearTimeout(timer);
    };
  }, [query, tab]);

  async function search() {
    if (tab === "tahlil") {
      return { tur: tab, items: await invoke("search_lab_values", { kisiId: person.id, text: query }) };
    }
    return { tur: tab, items: await invoke("search_documents", { kisiId: person.id, tur: tab, text: query }) };
  }

  async function runSearch() {
    if (query.trim() !== "") {
      setHits(await search());
    }
  }

  function openDocument(id) {
    openDocumentRef.current = id;
    setOpenDocumentId(id);
  }

  async function closeDocument() {
    openDocumentRef.current = null;
    setOpenDocumentId(null);
    await loadDocuments();
    await runSearch();
  }

  async function pickFiles() {
    const selected = await open({ multiple: true, filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (selected) {
      importFiles(Array.isArray(selected) ? selected : [selected]);
    }
  }

  async function importFiles(paths) {
    if (busyRef.current) {
      return;
    }
    const pdfs = paths.filter((path) => path.toLowerCase().endsWith(".pdf"));
    const counts = { tahlil: 0, radyoloji: 0, otherPerson: 0, duplicate: 0, failed: 0, notPdf: paths.length - pdfs.length };
    const added = [];
    const waiting = [];

    busyRef.current = true;
    setBusy(true);
    setSummary(null);

    for (const path of pdfs) {
      try {
        const result = await invoke("import_pdf", { kisiId: person.id, path, ignoreName: false });
        if (result.status === "added") {
          counts[result.tur] += 1;
          added.push(result.id);
        } else if (result.status === "duplicate") {
          counts.duplicate += 1;
        } else {
          waiting.push({ path, result });
        }
      } catch (e) {
        counts.failed += 1;
      }
    }

    busyRef.current = false;
    setBusy(false);
    setNewIds((old) => old.concat(added));
    setSummary(counts);
    setQueue(waiting);
    await loadDocuments();
  }

  async function resolveFirst(change) {
    if (change) {
      setSummary((old) => ({ ...old, [change.key]: old[change.key] + 1 }));
      if (change.id) {
        setNewIds((old) => old.concat([change.id]));
      }
    }
    setQueue((old) => old.slice(1));
    await loadDocuments();
  }

  if (openDocumentId !== null) {
    return <DocumentScreen documentId={openDocumentId} backLabel={`${person.ad} ${person.soyad}`} onBack={closeDocument} />;
  }

  const current = queue[0];
  if (current && current.result.status === "unrecognized") {
    return <ManualForm person={person} path={current.path} onDone={resolveFirst} />;
  }

  const documents = tab === "tahlil" ? labs : scans;

  return (
    <div className={"app" + (dragging ? " dragging" : "")}>
      <header className="topbar">
        <button className="back" onClick={onBack}>
          ‹ Kişiler
        </button>
        <Brand />
        <div className="topbar-spacer" />
      </header>

      <main className="page">
        <div className="person-header">
          <div className="person-title">
            <div className="avatar" style={AVATAR_COLORS[colorIndex % AVATAR_COLORS.length]}>
              {initials(person)}
            </div>
            <h1>
              {person.ad} {person.soyad}
            </h1>
            <button className="link edit-person" onClick={() => setEditingPerson(true)}>
              Düzenle
            </button>
          </div>
          <button className="primary" onClick={pickFiles} disabled={busy}>
            + PDF ekle
          </button>
        </div>

        <div className="tabs-row">
          <div className="tabs" role="tablist">
          <button role="tab" aria-selected={tab === "tahlil"} className={tab === "tahlil" ? "active" : ""} onClick={() => setTab("tahlil")}>
            Tahliller · {labs.length}
          </button>
          <button role="tab" aria-selected={tab === "radyoloji"} className={tab === "radyoloji" ? "active" : ""} onClick={() => setTab("radyoloji")}>
            Radyoloji · {scans.length}
          </button>
          </div>
          <label className="search">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true">
              <circle cx="11" cy="11" r="7" />
              <path d="m20 20-3.5-3.5" />
            </svg>
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={tab === "tahlil" ? "Tahlillerde ara" : "Radyolojide ara"}
              aria-label={tab === "tahlil" ? "Tahlillerde ara" : "Radyolojide ara"}
            />
            {query !== "" && (
              <button type="button" className="clear" aria-label="Aramayı temizle" onClick={() => setQuery("")}>
                ×
              </button>
            )}
          </label>
        </div>

        {busy && <div className="notice">PDF'ler okunuyor…</div>}
        {!busy && summary && queue.length === 0 && <SummaryNotice counts={summary} />}

        {hits !== null && hits.tur === "tahlil" ? (
          <LabResults query={query} hits={hits.items} onOpen={openDocument} />
        ) : hits !== null ? (
          <SearchResults query={query} tab={hits.tur} hits={hits.items} onOpen={openDocument} />
        ) : documents.length === 0 ? (
          <div className="empty">
            {tab === "tahlil" ? "Henüz tahlil yok." : "Henüz radyoloji raporu yok."} PDF'leri bu pencereye sürükleyin veya "PDF ekle"ye basın.
          </div>
        ) : (
          <DocumentList documents={documents} newIds={newIds} onOpen={openDocument} />
        )}

        {hits === null && documents.length > 0 && <p className="hint">PDF'leri bu pencereye sürükleyerek de ekleyebilirsiniz.</p>}
      </main>

      {current && current.result.status === "mismatch" && (
        <MismatchDialog person={person} path={current.path} result={current.result} onDone={resolveFirst} />
      )}

      {editingPerson && (
        <PersonEditDialog
          person={person}
          onCancel={() => setEditingPerson(false)}
          onSaved={(updated) => {
            setEditingPerson(false);
            onPersonChanged(updated);
          }}
          onDelete={() => {
            setEditingPerson(false);
            setDeletingPerson(true);
          }}
        />
      )}

      {deletingPerson && (
        <PersonDeleteDialog
          person={person}
          labCount={labs.length}
          scanCount={scans.length}
          onCancel={() => {
            setDeletingPerson(false);
            setEditingPerson(true);
          }}
          onDeleted={onPersonDeleted}
        />
      )}
    </div>
  );
}

function PersonEditDialog({ person, onCancel, onSaved, onDelete }) {
  const [ad, setAd] = useState(person.ad);
  const [soyad, setSoyad] = useState(person.soyad);
  const [error, setError] = useState("");

  async function save(event) {
    event.preventDefault();
    try {
      await invoke("update_person", { id: person.id, ad, soyad });
      onSaved({ ...person, ad: ad.trim(), soyad: soyad.trim() });
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <div className="overlay">
      <section className="dialog person-dialog" role="dialog" aria-modal="true" aria-labelledby="person-edit-title">
        <h2 id="person-edit-title">Kişiyi düzenle</h2>
        <p>Adı e-Nabız'daki gibi yazın; PDF'lerdeki isimle bu ad karşılaştırılır.</p>
        <form className="person-form" onSubmit={save}>
          <label>
            Ad
            <input value={ad} onChange={(e) => setAd(e.target.value)} autoFocus />
          </label>
          <label>
            Soyad
            <input value={soyad} onChange={(e) => setSoyad(e.target.value)} />
          </label>
          {error && <p className="error">{error}</p>}
          <div className="side-buttons row">
            <button type="button" className="secondary" onClick={onCancel}>
              Vazgeç
            </button>
            <button className="primary" disabled={ad.trim() === "" || soyad.trim() === ""}>
              Kaydet
            </button>
          </div>
        </form>
        <div className="dialog-divider" />
        <button className="danger-link" onClick={onDelete}>
          Kişiyi sil
        </button>
      </section>
    </div>
  );
}

function PersonDeleteDialog({ person, labCount, scanCount, onCancel, onDeleted }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const name = `${person.ad} ${person.soyad}`;
  const total = labCount + scanCount;
  const parts = [];
  if (labCount > 0) parts.push(`${labCount} tahlil`);
  if (scanCount > 0) parts.push(`${scanCount} radyoloji`);

  async function remove() {
    setBusy(true);
    try {
      await invoke("delete_person", { id: person.id });
      onDeleted();
    } catch (e) {
      setBusy(false);
      setError(String(e));
    }
  }

  return (
    <div className="overlay">
      <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="person-delete-title">
        <h2 id="person-delete-title">{name} silinsin mi?</h2>
        {total > 0 ? (
          <>
            <p>
              Kişiyle birlikte <strong>{total} belgesi</strong> ({parts.join(", ")}) ve PDF'leri kasadan kalıcı olarak silinir. Bu işlem geri
              alınamaz.
            </p>
            <p className="dialog-note">Belgeleri saklamak istiyorsanız önce her belgeyi açıp Düzenle ile başka bir kişiye taşıyın.</p>
          </>
        ) : (
          <p>Bu kişinin hiç belgesi yok. Kişi listeden kaldırılır.</p>
        )}
        {error && <p className="error">{error}</p>}
        <div className="dialog-buttons">
          <button className="danger" onClick={remove} disabled={busy}>
            {total > 0 ? `Kişiyi ve ${total} belgesini sil` : "Kişiyi sil"}
          </button>
          <button className="secondary" onClick={onCancel} disabled={busy} autoFocus>
            Vazgeç
          </button>
        </div>
      </section>
    </div>
  );
}

function SummaryNotice({ counts }) {
  const parts = [];
  if (counts.tahlil > 0) parts.push(`${counts.tahlil} tahlil eklendi`);
  if (counts.radyoloji > 0) parts.push(`${counts.radyoloji} radyoloji raporu eklendi`);
  if (counts.otherPerson > 0) parts.push(`${counts.otherPerson} belge başka kişiye eklendi`);
  if (counts.duplicate > 0) parts.push(`${counts.duplicate} PDF zaten kasadaydı, atlandı`);
  if (counts.failed > 0) parts.push(`${counts.failed} dosya okunamadı`);
  if (counts.notPdf > 0) parts.push(`${counts.notPdf} dosya PDF olmadığı için alınmadı`);
  if (parts.length === 0) {
    return null;
  }
  const isGood = counts.tahlil + counts.radyoloji + counts.otherPerson > 0;
  return <div className={"notice" + (isGood ? " good" : "")}>{parts.join(". ") + "."}</div>;
}

function documentLines(doc) {
  const details = [doc.hastane, doc.bolum].filter(Boolean).join(" · ");
  if (doc.tur === "radyoloji" && doc.baslik) {
    return { main: doc.baslik, sub: formatDate(doc.tarih) + (details ? " · " + details : "") };
  }
  return { main: formatDate(doc.tarih), sub: details || "—" };
}

function Snippet({ text }) {
  const pieces = [];
  let rest = text;
  while (rest.length > 0) {
    const start = rest.indexOf(MARK_START);
    if (start === -1) {
      pieces.push(rest);
      break;
    }
    const end = rest.indexOf(MARK_END, start);
    if (end === -1) {
      pieces.push(rest.replace(MARK_START, ""));
      break;
    }
    pieces.push(rest.slice(0, start));
    pieces.push(<mark key={pieces.length}>{rest.slice(start + 1, end)}</mark>);
    rest = rest.slice(end + 1);
  }
  return <div className="doc-snippet">{pieces}</div>;
}

function LabResults({ query, hits, onOpen }) {
  if (hits.length === 0) {
    return <div className="search-info">“{query.trim()}” bulunamadı.</div>;
  }

  const groups = [];
  const unread = [];
  for (const hit of hits) {
    if (hit.deger === null) {
      unread.push(hit);
      continue;
    }
    let group = groups.find((g) => g.key === hit.grup);
    if (!group) {
      group = { key: hit.grup, title: hit.grup_ad ?? hit.ad, items: [] };
      groups.push(group);
    }
    group.items.push(hit);
  }

  for (const group of groups) {
    group.chart = chartData(group.items);
  }

  return (
    <>
      {groups.map((group) => (
        <section key={group.key} className="value-group">
          <div className="value-group-header">
            <h2>{group.title}</h2>
            <div className="value-group-tools">
              {group.chart && <span className="value-summary">{chartSummary(group.chart)}</span>}
              <button className="ask-button" onClick={() => askAssistant({ soru: `${group.title} değerlerim hakkında: ` })}>
                Asistana sor
              </button>
            </div>
          </div>
          {group.chart && <ValueChart title={group.title} data={group.chart} onOpen={onOpen} />}
          <ul className="doc-list">
            {group.items.map((hit, index) => (
              <li key={hit.belge_id + "-" + index}>
                <button className="value-row" onClick={() => onOpen(hit.belge_id)}>
                  <span className="value">
                    {hit.deger}
                    {hit.birim && <span className="unit">{hit.birim}</span>}
                  </span>
                  <span className="value-meta">
                    <span className="value-date">{formatDate(hit.tarih)}</span>
                    {hit.hastane && <span className="value-place">{hit.hastane}</span>}
                  </span>
                  <span className="chevron" aria-hidden="true">
                    ›
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      ))}

      {unread.length > 0 && (
        <section className="value-group">
          <h2 className="muted">Raporda geçiyor, değeri okunamadı</h2>
          <ul className="doc-list">
            {unread.map((hit) => (
              <li key={hit.belge_id}>
                <button className="value-row" onClick={() => onOpen(hit.belge_id)}>
                  <span className="value-meta">
                    <span className="value-date">{formatDate(hit.tarih)}</span>
                    {hit.hastane && <span className="value-place">{hit.hastane}</span>}
                  </span>
                  <span className="chevron" aria-hidden="true">
                    ›
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}

function SearchResults({ query, tab, hits, onOpen }) {
  const typeName = tab === "tahlil" ? "tahlil" : "radyoloji raporu";
  const otherName = tab === "tahlil" ? "Radyoloji raporları" : "Tahliller";
  return (
    <>
      <div className="search-info">
        {hits.length === 0 ? (
          <>“{query.trim()}” için {typeName} bulunamadı.</>
        ) : (
          <>
            “{query.trim()}” için <strong>{hits.length} {typeName}</strong> bulundu.
          </>
        )}{" "}
        {otherName} bu aramaya dahil değil.
      </div>
      {hits.length > 0 && (
        <ul className="doc-list">
          {hits.map((hit) => {
            const lines = documentLines(hit);
            return (
              <li key={hit.id}>
                <button className="doc-row" onClick={() => onOpen(hit.id)}>
                  <div className="doc-main">{lines.main}</div>
                  <div className="doc-sub">{lines.sub}</div>
                  {hit.parca && <Snippet text={hit.parca} />}
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </>
  );
}

function DocumentList({ documents, newIds, onOpen }) {
  const groups = [];
  for (const doc of documents) {
    const year = doc.tarih.slice(0, 4);
    const last = groups[groups.length - 1];
    if (last && last.year === year) {
      last.items.push(doc);
    } else {
      groups.push({ year, items: [doc] });
    }
  }

  return groups.map((group) => (
    <section key={group.year} className="year-group">
      <div className="year">{group.year}</div>
      <ul className="doc-list">
        {group.items.map((doc) => {
          const lines = documentLines(doc);
          return (
            <li key={doc.id}>
              <button className="doc-row" onClick={() => onOpen(doc.id)}>
                <div className="doc-main">
                  {lines.main}
                  {newIds.includes(doc.id) && <span className="badge">Yeni</span>}
                </div>
                <div className="doc-sub">{lines.sub}</div>
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  ));
}

function MismatchDialog({ person, path, result, onDone }) {
  const [busy, setBusy] = useState(false);
  const personName = `${person.ad} ${person.soyad}`;

  async function addTo(kisiId, key) {
    setBusy(true);
    try {
      const added = await invoke("import_pdf", { kisiId, path, ignoreName: true });
      onDone({ key: key || added.tur, id: key ? null : added.id });
    } catch (e) {
      onDone({ key: "failed" });
    }
  }

  return (
    <div className="overlay">
      <section className="dialog" role="dialog" aria-modal="true">
        <h2>Bu belge {result.other_person ? result.other_person.name : result.pdf_name} adına</h2>
        <p>
          PDF'teki isim <strong>{result.pdf_name}</strong>, ama şu an <strong>{personName}</strong> sayfasındasınız.
        </p>
        <div className="dialog-buttons">
          {result.other_person && (
            <button className="primary" disabled={busy} onClick={() => addTo(result.other_person.id, "otherPerson")}>
              {result.other_person.name} kişisine ekle
            </button>
          )}
          <button className="secondary" disabled={busy} onClick={() => addTo(person.id, null)}>
            Yine de {personName} kişisine ekle
          </button>
          <button className="link" disabled={busy} onClick={() => onDone(null)}>
            Ekleme
          </button>
        </div>
      </section>
    </div>
  );
}

function ManualForm({ person, path, onDone }) {
  const [tur, setTur] = useState("tahlil");
  const [tarih, setTarih] = useState("");
  const [baslik, setBaslik] = useState("");
  const [hastane, setHastane] = useState("");
  const [bolum, setBolum] = useState("");
  const [error, setError] = useState("");
  const fileName = path.split(/[\\/]/).pop();

  async function save(event) {
    event.preventDefault();
    try {
      const id = await invoke("add_manual_pdf", { kisiId: person.id, path, tur, tarih, baslik, hastane, bolum });
      onDone({ key: tur, id });
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <div className="app">
      <header className="topbar">
        <div className="topbar-spacer" />
        <div className="brand">Belge bilgileri</div>
        <div className="topbar-spacer" />
      </header>
      <main className="page narrow">
        <div className="notice warn">
          <strong>{fileName}</strong> okunamadı. Türünü ve tarihini siz girin; belge {person.ad} {person.soyad} kişisine eklenecek.
        </div>
        <form className="manual-form" onSubmit={save}>
          <div className="field full">
            <span>Tür</span>
            <div className="tabs">
              <button type="button" className={tur === "tahlil" ? "active" : ""} onClick={() => setTur("tahlil")}>
                Tahlil
              </button>
              <button type="button" className={tur === "radyoloji" ? "active" : ""} onClick={() => setTur("radyoloji")}>
                Radyoloji
              </button>
            </div>
          </div>
          <label className="field">
            <span>Tarih</span>
            <input type="date" value={tarih} onChange={(e) => setTarih(e.target.value)} />
          </label>
          <label className="field">
            <span>Başlık (isteğe bağlı)</span>
            <input value={baslik} onChange={(e) => setBaslik(e.target.value)} placeholder="Örn. Akciğer grafisi" />
          </label>
          <label className="field">
            <span>Hastane (isteğe bağlı)</span>
            <input value={hastane} onChange={(e) => setHastane(e.target.value)} />
          </label>
          <label className="field">
            <span>Bölüm / doktor (isteğe bağlı)</span>
            <input value={bolum} onChange={(e) => setBolum(e.target.value)} />
          </label>
          {error && <p className="error full">{error}</p>}
          <div className="form-buttons full">
            <button type="button" className="secondary" onClick={() => onDone(null)}>
              Ekleme
            </button>
            <button className="primary" disabled={tarih === ""}>
              Kaydet
            </button>
          </div>
        </form>
      </main>
    </div>
  );
}
