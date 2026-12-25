/** the name inside a magnet link, or an empty string */
export function magnetName(magnetLink: string): string {
  return new URLSearchParams(magnetLink.split("?")[1]).get("dn") ?? "";
}
