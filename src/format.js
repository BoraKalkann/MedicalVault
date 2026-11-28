export const AVATAR_COLORS = [
  { background: "#e3eefc", color: "#0058b0" },
  { background: "#fbe9e1", color: "#9a3d12" },
  { background: "#e3f4e8", color: "#1a6b34" },
  { background: "#f1e6fa", color: "#6b2fa0" },
];

export function initials(person) {
  return (person.ad[0] + person.soyad[0]).toLocaleUpperCase("tr-TR");
}

export function formatDate(isoDate) {
  const date = new Date(isoDate.slice(0, 10) + "T00:00:00");
  return date.toLocaleDateString("tr-TR", { day: "numeric", month: "long", year: "numeric" });
}

export function pdfUrl(documentId) {
  if (navigator.userAgent.includes("Windows")) {
    return `http://vault.localhost/doc/${documentId}`;
  }
  return `vault://localhost/doc/${documentId}`;
}
