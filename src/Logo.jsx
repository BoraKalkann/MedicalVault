import logo from "./assets/logo.png";

export function Logo({ size }) {
  return <img src={logo} alt="" aria-hidden="true" width={size} height={size} className="logo" />;
}

export function Brand() {
  return (
    <div className="brand">
      <Logo size={32} />
      MedVault
    </div>
  );
}
