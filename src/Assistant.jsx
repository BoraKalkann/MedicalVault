import { Fragment, useEffect, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { formatDate } from "./format";
import { Brand } from "./Logo";

const ASK_EVENT = "medvault-asistan";

const EXAMPLES = ["TSH değerlerim nasıl gidiyor?", "Son tahlilimde yüksek çıkan bir şey var mı?", "Ferritin düşüklüğünde ne yemeliyim?"];

export function askAssistant(detail) {
  window.dispatchEvent(new CustomEvent(ASK_EVENT, { detail }));
}

function FaceIcon({ size }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="#fff" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M21 12a8 8 0 0 1-11.6 7.1L4 20l1-4.6A8 8 0 1 1 21 12Z" />
      <circle cx="9.5" cy="10.5" r="1.1" fill="#fff" stroke="none" />
      <circle cx="14.5" cy="10.5" r="1.1" fill="#fff" stroke="none" />
      <path d="M9.5 13.8c1.4 1.2 3.6 1.2 5 0" />
    </svg>
  );
}

function CloseIcon() {
  return (
    <svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="#fff" strokeWidth="2.4" strokeLinecap="round" aria-hidden="true">
      <path d="M6 6l12 12M18 6 6 18" />
    </svg>
  );
}

export function AssistantBubble({ currentPersonId, onOpenSettings }) {
  const [open, setOpen] = useState(false);
  const [status, setStatus] = useState(null);
  const [people, setPeople] = useState([]);
  const [kisiId, setKisiId] = useState(currentPersonId ?? null);
  const [chatId, setChatId] = useState(null);
  const [messages, setMessages] = useState([]);
  const [view, setView] = useState("chat");
  const [chats, setChats] = useState([]);
  const [input, setInput] = useState("");
  const [focus, setFocus] = useState(null);
  const [busy, setBusy] = useState(false);
  const [liveText, setLiveText] = useState("");
  const [liveNote, setLiveNote] = useState("Düşünüyor…");
  const [error, setError] = useState("");
  const session = useRef(0);
  const liveTarget = useRef("");
  const liveShown = useRef("");
  const pendingReply = useRef(null);
  const kisiRef = useRef(kisiId);
  const listRef = useRef(null);
  const inputRef = useRef(null);

  function choosePerson(id) {
    kisiRef.current = id;
    setKisiId(id);
  }

  function resetChat() {
    session.current += 1;
    pendingReply.current = null;
    setChatId(null);
    setMessages([]);
    setFocus(null);
    setError("");
    setBusy(false);
    setView("chat");
  }

  async function refresh() {
    try {
      const [nextStatus, nextPeople] = await Promise.all([invoke("assistant_status"), invoke("list_people")]);
      setStatus(nextStatus);
      setPeople(nextPeople);
      if (!nextPeople.some((person) => person.id === kisiRef.current)) {
        choosePerson(nextPeople.length > 0 ? nextPeople[0].id : null);
        resetChat();
      }
    } catch (e) {
      setError(String(e));
    }
  }

  useEffect(() => {
    if (currentPersonId != null && currentPersonId !== kisiRef.current) {
      choosePerson(currentPersonId);
      resetChat();
    }
  }, [currentPersonId]);

  useEffect(() => {
    if (open) {
      refresh();
    }
  }, [open]);

  useEffect(() => {
    function onAsk(event) {
      const detail = event.detail || {};
      if (detail.kisiId != null && detail.kisiId !== kisiRef.current) {
        choosePerson(detail.kisiId);
        resetChat();
      }
      setFocus(detail.belgeId != null ? { belgeId: detail.belgeId, label: detail.label } : null);
      if (detail.soru) {
        setInput(detail.soru);
      }
      setView("chat");
      setOpen(true);
      setTimeout(() => inputRef.current && inputRef.current.focus(), 50);
    }
    window.addEventListener(ASK_EVENT, onAsk);
    return () => window.removeEventListener(ASK_EVENT, onAsk);
  }, []);

  useEffect(() => {
    if (listRef.current) {
      listRef.current.scrollTop = listRef.current.scrollHeight;
    }
  }, [messages, busy, liveText, open, view]);

  useEffect(() => {
    if (!busy) {
      return;
    }
    const timer = setInterval(() => {
      const full = liveTarget.current;
      let shown = liveShown.current;
      if (!full.startsWith(shown)) {
        shown = "";
      }
      if (shown.length < full.length) {
        const step = Math.max(2, Math.ceil((full.length - shown.length) / 40));
        shown = full.slice(0, shown.length + step);
      }
      liveShown.current = shown;
      setLiveText(shown);

      const reply = pendingReply.current;
      if (reply && shown.length >= full.length) {
        pendingReply.current = null;
        liveTarget.current = "";
        liveShown.current = "";
        setLiveText("");
        setChatId(reply.chat_id);
        setMessages((old) => [...old, { rol: "assistant", metin: reply.cevap, gonderilen: reply.gonderilen }]);
        setBusy(false);
      }
    }, 25);
    return () => clearInterval(timer);
  }, [busy]);

  async function send(event) {
    if (event) {
      event.preventDefault();
    }
    const question = input.trim();
    if (question === "" || busy || kisiId === null) {
      return;
    }
    const mySession = session.current;
    const sentFocus = focus;
    setMessages((old) => [...old, { rol: "user", metin: question, gonderilen: [], belge: sentFocus ? sentFocus.label : null }]);
    setInput("");
    setFocus(null);
    liveTarget.current = "";
    liveShown.current = "";
    pendingReply.current = null;
    setLiveText("");
    setLiveNote("Düşünüyor…");
    setBusy(true);
    setError("");
    const onEvent = new Channel();
    onEvent.onmessage = (event) => {
      if (session.current !== mySession) {
        return;
      }
      if (event.kind === "text") {
        liveTarget.current += event.text;
      } else if (event.kind === "tool") {
        liveTarget.current = "";
        setLiveNote("Kayıtlarınıza bakıyorum…");
      }
    };
    try {
      const reply = await invoke("assistant_ask", {
        kisiId,
        chatId,
        question,
        belgeId: sentFocus ? sentFocus.belgeId : null,
        onEvent,
      });
      if (session.current !== mySession) {
        return;
      }
      liveTarget.current = reply.cevap;
      pendingReply.current = reply;
    } catch (e) {
      if (session.current !== mySession) {
        return;
      }
      liveTarget.current = "";
      liveShown.current = "";
      setLiveText("");
      setError(String(e));
      setMessages((old) => old.slice(0, -1));
      setInput(question);
      setFocus(sentFocus);
      setBusy(false);
    }
  }

  async function showHistory() {
    if (kisiId === null) {
      return;
    }
    try {
      setChats(await invoke("assistant_chats", { kisiId }));
      setView("history");
    } catch (e) {
      setError(String(e));
    }
  }

  async function openChat(id) {
    try {
      const chat = await invoke("assistant_chat", { id });
      resetChat();
      setChatId(chat.id);
      setMessages(chat.mesajlar);
    } catch (e) {
      setError(String(e));
    }
  }

  async function turnOn() {
    try {
      await invoke("assistant_set_enabled", { enabled: true });
      await refresh();
    } catch (e) {
      setError(String(e));
    }
  }

  const named = status && status.has_key && status.consented && status.name;
  const ready = named && status.enabled && people.length > 0;
  const person = people.find((p) => p.id === kisiId);
  const displayName = (status && status.name) || "Asistan";

  return (
    <>
      {open && (
        <section
          className="assistant-panel"
          role="dialog"
          aria-label={displayName}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              setOpen(false);
            }
          }}
        >
          <header className="assistant-head">
            <div className="assistant-face small">
              <FaceIcon size={24} />
            </div>
            <div className="assistant-title">
              <div className="assistant-name">{displayName}</div>
              {ready && (
                <label className="assistant-person">
                  <span className="visually-hidden">Kişi</span>
                  <select
                    value={kisiId ?? ""}
                    disabled={busy}
                    onChange={(event) => {
                      choosePerson(Number(event.target.value));
                      resetChat();
                    }}
                  >
                    {people.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.ad} {p.soyad} için
                      </option>
                    ))}
                  </select>
                </label>
              )}
            </div>
            {ready && (
              <>
                <button className="icon-button" aria-label="Önceki sohbetler" title="Önceki sohbetler" onClick={showHistory} disabled={busy}>
                  <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                    <circle cx="12" cy="12" r="9" />
                    <path d="M12 7v5l3 2" />
                  </svg>
                </button>
                <button className="icon-button" aria-label="Yeni sohbet" title="Yeni sohbet" onClick={resetChat}>
                  <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true">
                    <path d="M12 5v14M5 12h14" />
                  </svg>
                </button>
              </>
            )}
          </header>

          {status === null && <div className="assistant-body center">Yükleniyor…</div>}

          {status && !status.has_key && (
            <div className="assistant-body center">
              <h2>Asistan henüz ayarlanmadı</h2>
              <p>Kullanmak için bir Anthropic API anahtarı gerekiyor. Anahtarı asistan ayarlarından girebilirsiniz.</p>
              <button
                className="primary"
                onClick={() => {
                  setOpen(false);
                  onOpenSettings();
                }}
              >
                Ayarlara git
              </button>
            </div>
          )}

          {status && status.has_key && (!status.consented || !status.name) && (
            <Setup status={status} onDone={refresh} onLater={() => setOpen(false)} />
          )}

          {named && !status.enabled && (
            <div className="assistant-body center">
              <h2>Asistan kapalı</h2>
              <p>Kapalıyken hiçbir şey internete gönderilmez.</p>
              <button className="primary" onClick={turnOn}>
                Asistanı aç
              </button>
            </div>
          )}

          {named && status.enabled && people.length === 0 && (
            <div className="assistant-body center">
              <p>Asistanı kullanmak için önce bir kişi ekleyin.</p>
            </div>
          )}

          {ready && view === "history" && (
            <div className="assistant-body">
              <div className="history-head">
                <h2>Önceki sohbetler</h2>
                <button className="link" onClick={() => setView("chat")}>
                  Geri
                </button>
              </div>
              {chats.length === 0 && <p className="muted">{person ? `${person.ad} ${person.soyad}` : "Bu kişi"} için kayıtlı sohbet yok.</p>}
              <ul className="history-list">
                {chats.map((chat) => (
                  <li key={chat.id}>
                    <button onClick={() => openChat(chat.id)}>
                      <span className="history-title">{chat.baslik}</span>
                      <span className="history-date">{formatDate(chat.guncelleme)}</span>
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          )}

          {ready && view === "chat" && (
            <>
              <div className="assistant-messages" ref={listRef}>
                {messages.length === 0 && !busy && (
                  <div className="assistant-hello">
                    <p>
                      Merhaba, ben {displayName}! Tahlil sonuçları ya da sağlıkla ilgili aklınıza takılan her şeyi bana sorabilirsiniz. Şu an {person ? `${person.ad} ${person.soyad}` : "seçili kişinin"} kayıtlarına bakıyorum.
                    </p>
                    <div className="examples">
                      {EXAMPLES.map((example) => (
                        <button key={example} className="example" onClick={() => setInput(example)}>
                          {example}
                        </button>
                      ))}
                    </div>
                  </div>
                )}
                {messages.map((message, index) =>
                  message.rol === "user" ? (
                    <div key={index} className="msg-user">
                      {message.belge && <div className="msg-focus">{message.belge}</div>}
                      {message.metin}
                    </div>
                  ) : (
                    <article key={index} className="msg-assistant">
                      <div className="msg-text">
                        <RichText text={message.metin} />
                      </div>
                      <div className="msg-sent">
                        {message.gonderilen && message.gonderilen.length > 0
                          ? `Gönderilen: ${message.gonderilen.join("; ")}. Kimlik bilgisi gönderilmedi.`
                          : "Kişisel veri gönderilmedi."}
                      </div>
                    </article>
                  ),
                )}
                {busy && (
                  <div className="msg-assistant">
                    {liveText === "" ? (
                      <div className="msg-text typing" aria-live="polite">
                        {liveNote}
                      </div>
                    ) : (
                      <div className="msg-text">
                        <RichText text={liveText} />
                      </div>
                    )}
                  </div>
                )}
              </div>

              <form className="assistant-input" onSubmit={send}>
                {error && <p className="error small">{error}</p>}
                {focus && (
                  <div className="focus-chip">
                    <span>Bu rapor: {focus.label}</span>
                    <button type="button" aria-label="Raporu kaldır" onClick={() => setFocus(null)}>
                      ×
                    </button>
                  </div>
                )}
                <div className="input-row">
                  <label htmlFor="assistant-question" className="visually-hidden">
                    Sorunuzu yazın
                  </label>
                  <textarea
                    id="assistant-question"
                    ref={inputRef}
                    rows={1}
                    value={input}
                    placeholder="Sorunuzu yazın"
                    onChange={(event) => setInput(event.target.value)}
                    onKeyDown={(event) => {
                      if (event.key === "Enter" && !event.shiftKey) {
                        event.preventDefault();
                        send();
                      }
                    }}
                  />
                  <button className="send" aria-label="Gönder" disabled={busy || input.trim() === ""}>
                    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="#fff" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                      <path d="M12 19V5M6 11l6-6 6 6" />
                    </svg>
                  </button>
                </div>
                <p className="assistant-note">Asistan doktor değildir. Acil bir durumda 112'yi arayın.</p>
              </form>
            </>
          )}

          {!ready && error && <p className="error small assistant-error">{error}</p>}
        </section>
      )}

      <button className="assistant-bubble" aria-label={open ? "Asistanı kapat" : "Asistanı aç"} aria-expanded={open} onClick={() => setOpen(!open)}>
        {open ? <CloseIcon /> : <FaceIcon size={34} />}
      </button>
    </>
  );
}

function Setup({ status, onDone, onLater }) {
  const [name, setName] = useState(status.name || "");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  async function save(event) {
    event.preventDefault();
    setBusy(true);
    setError("");
    try {
      await invoke("assistant_set_name", { name });
      if (!status.consented) {
        await invoke("assistant_accept");
      }
      await onDone();
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  }

  return (
    <form className="assistant-setup" onSubmit={save}>
      <div className="assistant-body">
        <label className="field">
          <span className="settings-title">Asistanınıza bir isim verin</span>
          <input value={name} maxLength={24} placeholder="Örn. Şifa" autoFocus onChange={(event) => setName(event.target.value)} />
        </label>
        {error && <p className="error small">{error}</p>}
        <p className="muted">Size bu isimle cevap verecek. Sonra asistan ayarlarından değiştirebilirsiniz.</p>
        {!status.consented && <ConsentItems />}
      </div>
      <div className="assistant-actions">
        <button type="button" className="secondary" onClick={onLater}>
          Şimdi değil
        </button>
        <button className="primary" disabled={busy || name.trim() === ""}>
          {status.consented ? "Kaydet" : "Anladım, aç"}
        </button>
      </div>
    </form>
  );
}

function ConsentItems() {
  const items = [
    ["Sorunuz internete gider.", "Soruyla ilgili değerler ya da rapor metni Claude yapay zekâsına (Anthropic) gönderilir; ne gittiği her cevabın altında yazar."],
    ["Kimliğiniz gönderilmez.", "Ad, soyad, TC ve doğum tarihi gitmez."],
    ["Doktorun yerini tutmaz.", "Teşhis koymaz; ilaç ya da doz önermez. Acil bir durumda 112'yi arayın."],
    ["Sohbetler bu bilgisayarda kalır.", "Kasada şifreli saklanır."],
  ];
  return (
    <>
      <h2>Açmadan önce</h2>
      <ul className="consent-list">
        {items.map(([title, text]) => (
          <li key={title}>
            <strong>{title}</strong> {text}
          </li>
        ))}
      </ul>
    </>
  );
}

function RichText({ text }) {
  const blocks = [];
  let list = null;
  for (const raw of text.split("\n")) {
    const line = raw.trim().replace(/^#+\s*/, "");
    const item = line.match(/^[-•*]\s+(.*)$/);
    if (item) {
      if (!list) {
        list = { type: "list", items: [] };
        blocks.push(list);
      }
      list.items.push(item[1]);
      continue;
    }
    list = null;
    if (line === "") {
      blocks.push({ type: "gap" });
      continue;
    }
    const last = blocks[blocks.length - 1];
    if (last && last.type === "p") {
      last.lines.push(line);
    } else {
      blocks.push({ type: "p", lines: [line] });
    }
  }

  return blocks
    .filter((block) => block.type !== "gap")
    .map((block, index) =>
      block.type === "list" ? (
        <ul key={index}>
          {block.items.map((item, itemIndex) => (
            <li key={itemIndex}>
              <Inline text={item} />
            </li>
          ))}
        </ul>
      ) : (
        <p key={index}>
          {block.lines.map((line, lineIndex) => (
            <Fragment key={lineIndex}>
              {lineIndex > 0 && <br />}
              <Inline text={line} />
            </Fragment>
          ))}
        </p>
      ),
    );
}

function Inline({ text }) {
  const parts = text.split(/\*\*(.+?)\*\*/g);
  return parts.map((part, index) => (index % 2 === 1 ? <strong key={index}>{part}</strong> : <Fragment key={index}>{part}</Fragment>));
}

export function AssistantSettings({ onBack }) {
  const [status, setStatus] = useState(null);
  const [key, setKey] = useState("");
  const [name, setName] = useState("");
  const [feedback, setFeedback] = useState(null);
  const [confirmDelete, setConfirmDelete] = useState(false);

  async function load() {
    try {
      const next = await invoke("assistant_status");
      setStatus(next);
      setName(next.name || "");
    } catch (e) {
      setFeedback({ where: "page", text: String(e), good: false });
    }
  }

  useEffect(() => {
    load();
  }, []);

  async function run(where, action, done) {
    setFeedback(null);
    try {
      await action();
      await load();
      if (done) {
        setFeedback({ where, text: done, good: true });
      }
    } catch (e) {
      setFeedback({ where, text: String(e), good: false });
    }
  }

  function feedbackFor(where) {
    if (!feedback || feedback.where !== where) {
      return null;
    }
    return feedback.good ? <p className="notice good">{feedback.text}</p> : <p className="error">{feedback.text}</p>;
  }

  return (
    <div className="app">
      <header className="topbar">
        <button className="back" onClick={onBack}>
          ‹ Kişiler
        </button>
        <Brand />
        <div className="topbar-spacer" />
      </header>
      <main className="page narrow">
        <h1>Asistan ayarları</h1>
        {status && (
          <>
            <section className="settings-card row">
              <div>
                <div className="settings-title" id="assistant-switch">
                  Asistan
                </div>
                <div className="muted">Kapalıyken hiçbir şey internete gönderilmez.</div>
              </div>
              <button
                className={"switch" + (status.enabled ? " on" : "")}
                role="switch"
                aria-checked={status.enabled}
                aria-labelledby="assistant-switch"
                onClick={() => run("switch", () => invoke("assistant_set_enabled", { enabled: !status.enabled }))}
              >
                <span />
              </button>
            </section>
            {feedbackFor("switch")}

            <form
              className="settings-card"
              onSubmit={(event) => {
                event.preventDefault();
                run("name", () => invoke("assistant_set_name", { name }), "İsim kaydedildi.");
              }}
            >
              <label className="field">
                <span className="settings-title">Asistanın adı</span>
                <input
                  value={name}
                  maxLength={24}
                  placeholder="Örn. Şifa"
                  onChange={(event) => {
                    setName(event.target.value);
                    if (feedback && feedback.where === "name") {
                      setFeedback(null);
                    }
                  }}
                />
              </label>
              {feedbackFor("name")}
              <div className="form-buttons">
                <button className="primary" disabled={name.trim() === "" || name.trim() === (status.name || "")}>
                  Kaydet
                </button>
              </div>
            </form>

            <form
              className="settings-card"
              onSubmit={(event) => {
                event.preventDefault();
                run("key", async () => {
                  await invoke("assistant_save_key", { key });
                  setKey("");
                }, "Anahtar kaydedildi.");
              }}
            >
              <label className="field">
                <span className="settings-title">API anahtarı</span>
                <input
                  type="password"
                  value={key}
                  autoComplete="off"
                  placeholder={status.has_key ? "Kayıtlı anahtar var; değiştirmek için yenisini girin" : "sk-ant-…"}
                  onChange={(event) => setKey(event.target.value)}
                />
              </label>
              {feedbackFor("key")}
              <p className="muted">
                Anahtarı Anthropic Console'dan (console.anthropic.com) alırsınız. Kasada şifreli saklanır; yalnız soru gönderilirken kullanılır. Kalan kredi ve harcama Console'da görünür.
              </p>
              <div className="form-buttons">
                {status.has_key && (
                  <button type="button" className="danger-link" onClick={() => run("key", () => invoke("assistant_delete_key"), "Anahtar silindi.")}>
                    Anahtarı sil
                  </button>
                )}
                <button className="primary" disabled={key.trim() === ""}>
                  Kaydet
                </button>
              </div>
            </form>

            <section className="settings-card row">
              <div>
                <div className="settings-title">Sohbet geçmişi</div>
                <div className="muted">Bütün kişilerin asistan sohbetleri kalıcı olarak silinir.</div>
              </div>
              {confirmDelete ? (
                <div className="confirm-row">
                  <button className="secondary" onClick={() => setConfirmDelete(false)}>
                    Vazgeç
                  </button>
                  <button
                    className="danger"
                    onClick={() => {
                      setConfirmDelete(false);
                      run("history", () => invoke("assistant_delete_history"), "Sohbet geçmişi silindi.");
                    }}
                  >
                    Evet, sil
                  </button>
                </div>
              ) : (
                <button className="danger-outline" onClick={() => setConfirmDelete(true)}>
                  Geçmişi sil
                </button>
              )}
            </section>
            {feedbackFor("history")}
          </>
        )}
        {feedbackFor("page")}
      </main>
    </div>
  );
}
