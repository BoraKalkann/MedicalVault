import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { PeopleScreen, PersonScreen } from "./People";
import { Logo } from "./Logo";
import { AssistantBubble, AssistantSettings } from "./Assistant";

function PinInput({ value, onChange, onComplete, disabled }) {
  const inputRef = useRef(null);

  useEffect(() => {
    if (!disabled) {
      inputRef.current.focus();
    }
  }, [disabled]);

  function handleChange(event) {
    const digits = event.target.value.replace(/\D/g, "").slice(0, 6);
    onChange(digits);
    if (digits.length === 6) {
      onComplete(digits);
    }
  }

  const boxes = [];
  for (let i = 0; i < 6; i++) {
    const filled = i < value.length;
    const active = i === value.length && !disabled;
    boxes.push(
      <div key={i} className={"pin-box" + (active ? " active" : "")}>
        {filled ? "•" : ""}
      </div>,
    );
  }

  return (
    <div className="pin" onClick={() => inputRef.current.focus()}>
      {boxes}
      <input
        ref={inputRef}
        className="pin-hidden"
        value={value}
        onChange={handleChange}
        inputMode="numeric"
        autoComplete="off"
        disabled={disabled}
      />
    </div>
  );
}

function NewPinForm({ firstText, onSubmit, busy, error }) {
  const [first, setFirst] = useState(null);
  const [pin, setPin] = useState("");
  const [mismatch, setMismatch] = useState(false);

  function handleComplete(digits) {
    if (first === null) {
      setFirst(digits);
      setPin("");
      setMismatch(false);
      return;
    }
    if (digits !== first) {
      setFirst(null);
      setPin("");
      setMismatch(true);
      return;
    }
    setPin("");
    setFirst(null);
    onSubmit(digits);
  }

  let text = first === null ? firstText : "Aynı PIN'i bir kez daha girin.";
  if (busy) {
    text = "Lütfen bekleyin…";
  }

  return (
    <>
      <p className="subtitle">{text}</p>
      <PinInput key={first === null ? "first" : "second"} value={pin} onChange={setPin} onComplete={handleComplete} disabled={busy} />
      {mismatch && <p className="error">PIN'ler aynı değil. Baştan girin.</p>}
      {error && <p className="error">{error}</p>}
    </>
  );
}

function SetupScreen({ onDone }) {
  const [code, setCode] = useState(null);
  const [backedUp, setBackedUp] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function handlePin(pin) {
    setBusy(true);
    setError("");
    try {
      const recoveryCode = await invoke("setup_begin", { pin });
      setCode(recoveryCode);
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  }

  async function finish() {
    setBusy(true);
    try {
      await invoke("setup_finish");
      onDone();
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  }

  if (code) {
    return (
      <main className="screen">
        <h1>Kurtarma kodunuz</h1>
        <p className="subtitle">PIN'i unutursanız kasayı yalnız bu kodla açabilirsiniz.</p>
        <div className="code">{code}</div>
        <p className="warning">
          Bu kodu kaybederseniz ve PIN'i unutursanız belgeleriniz açılamaz. Kod bir daha gösterilmeyecek.
        </p>
        <label className="check">
          <input type="checkbox" checked={backedUp} onChange={(e) => setBackedUp(e.target.checked)} />
          Kurtarma kodunu yedekledim
        </label>
        <button className="primary" disabled={!backedUp || busy} onClick={finish}>
          Devam
        </button>
        {error && <p className="error">{error}</p>}
      </main>
    );
  }

  return (
    <main className="screen">
      <h1 className="title-with-logo">
        <Logo size={52} />
        MedVault'a hoş geldiniz
      </h1>
      <NewPinForm
        firstText="Belgelerinizi korumak için 6 haneli bir PIN belirleyin."
        onSubmit={handlePin}
        busy={busy}
        error={error}
      />
    </main>
  );
}

function LockScreen({ onUnlocked, onForgot }) {
  const [pin, setPin] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function handleComplete(digits) {
    setBusy(true);
    setError("");
    try {
      await invoke("unlock", { pin: digits });
      onUnlocked();
    } catch (e) {
      setError(String(e));
      setPin("");
      setBusy(false);
    }
  }

  return (
    <main className="screen">
      <h1 className="title-with-logo">
        <Logo size={52} />
        MedVault
      </h1>
      <p className="subtitle">{busy ? "Açılıyor…" : "PIN'inizi girin."}</p>
      <PinInput value={pin} onChange={setPin} onComplete={handleComplete} disabled={busy} />
      {error && <p className="error">{error}</p>}
      <button className="link" onClick={onForgot}>
        PIN'imi unuttum
      </button>
    </main>
  );
}

function RecoverScreen({ onUnlocked, onBack }) {
  const [code, setCode] = useState("");
  const [codeEntered, setCodeEntered] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function handleNewPin(newPin) {
    setBusy(true);
    setError("");
    try {
      await invoke("recover", { code, newPin });
      onUnlocked();
    } catch (e) {
      setError(String(e));
      setCodeEntered(false);
      setBusy(false);
    }
  }

  if (!codeEntered) {
    return (
      <main className="screen">
        <h1>PIN'i sıfırla</h1>
        <p className="subtitle">Kurulumda yedeklediğiniz kurtarma kodunu girin.</p>
        <input
          className="code-input"
          value={code}
          onChange={(e) => setCode(e.target.value.toUpperCase())}
          placeholder="XXXX-XXXX-XXXX-XXXX-XXXX"
          autoFocus
        />
        {error && <p className="error">{error}</p>}
        <button className="primary" disabled={code.trim() === ""} onClick={() => setCodeEntered(true)}>
          Devam
        </button>
        <button className="link" onClick={onBack}>
          Geri
        </button>
      </main>
    );
  }

  return (
    <main className="screen">
      <h1>Yeni PIN</h1>
      <NewPinForm firstText="Yeni 6 haneli PIN'inizi girin." onSubmit={handleNewPin} busy={busy} error={error} />
    </main>
  );
}

function ChangePinScreen({ onDone }) {
  const [oldPin, setOldPin] = useState(null);
  const [pin, setPin] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [done, setDone] = useState(false);

  async function handleNewPin(newPin) {
    setBusy(true);
    setError("");
    try {
      await invoke("change_pin", { oldPin, newPin });
      setDone(true);
    } catch (e) {
      setError(String(e));
      setOldPin(null);
    }
    setBusy(false);
  }

  if (done) {
    return (
      <main className="screen">
        <h1>PIN değiştirildi</h1>
        <p className="subtitle">Bir sonraki açılışta yeni PIN'inizi kullanın.</p>
        <button className="primary" onClick={onDone}>
          Tamam
        </button>
      </main>
    );
  }

  if (oldPin === null) {
    return (
      <main className="screen">
        <h1>PIN'i değiştir</h1>
        <p className="subtitle">Önce şu anki PIN'inizi girin.</p>
        <PinInput
          value={pin}
          onChange={setPin}
          onComplete={(digits) => {
            setOldPin(digits);
            setPin("");
            setError("");
          }}
        />
        {error && <p className="error">{error}</p>}
        <button className="link" onClick={onDone}>
          Vazgeç
        </button>
      </main>
    );
  }

  return (
    <main className="screen">
      <h1>PIN'i değiştir</h1>
      <NewPinForm firstText="Yeni 6 haneli PIN'inizi girin." onSubmit={handleNewPin} busy={busy} error={error} />
    </main>
  );
}

function App() {
  const [screen, setScreen] = useState("loading");
  const [openPerson, setOpenPerson] = useState(null);

  useEffect(() => {
    invoke("status").then(setScreen);
  }, []);

  if (screen === "setup") {
    return <SetupScreen onDone={() => setScreen("unlocked")} />;
  }
  if (screen === "locked") {
    return <LockScreen onUnlocked={() => setScreen("unlocked")} onForgot={() => setScreen("recover")} />;
  }
  if (screen === "recover") {
    return <RecoverScreen onUnlocked={() => setScreen("unlocked")} onBack={() => setScreen("locked")} />;
  }
  const bubble = (
    <AssistantBubble
      currentPersonId={screen === "person" && openPerson ? openPerson.person.id : null}
      onOpenSettings={() => setScreen("assistantSettings")}
    />
  );

  if (screen === "unlocked") {
    return (
      <>
        <PeopleScreen
          onChangePin={() => setScreen("changePin")}
          onOpenAssistantSettings={() => setScreen("assistantSettings")}
          onOpenPerson={(person, colorIndex) => {
            setOpenPerson({ person, colorIndex });
            setScreen("person");
          }}
        />
        {bubble}
      </>
    );
  }
  if (screen === "person") {
    return (
      <>
        <PersonScreen
          person={openPerson.person}
          colorIndex={openPerson.colorIndex}
          onBack={() => setScreen("unlocked")}
          onPersonChanged={(person) => setOpenPerson({ ...openPerson, person })}
          onPersonDeleted={() => setScreen("unlocked")}
        />
        {bubble}
      </>
    );
  }
  if (screen === "assistantSettings") {
    return (
      <>
        <AssistantSettings onBack={() => setScreen("unlocked")} />
        {bubble}
      </>
    );
  }
  if (screen === "changePin") {
    return <ChangePinScreen onDone={() => setScreen("unlocked")} />;
  }
  return null;
}

export default App;
