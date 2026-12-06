# Flat Shiba head modeled on Michael's dog. viewBox 0 0 64 64.
TAN="#c8742f"; BLACK="#221a15"; CREAM="#f7ecdf"; INNER="#f1cfae"; TEAL="#7cc4b6"; RUST="#c4613a"; INK="#1d1612"
def head(eyes="open"):
    e = (f'<ellipse cx="23.5" cy="31" rx="2.7" ry="2.1" fill="{INK}" transform="rotate(-12 23.5 31)"/>'
         f'<ellipse cx="40.5" cy="31" rx="2.7" ry="2.1" fill="{INK}" transform="rotate(12 40.5 31)"/>'
         f'<circle cx="24.3" cy="30.3" r="0.7" fill="#fff"/><circle cx="41.3" cy="30.3" r="0.7" fill="#fff"/>') if eyes=="open" else \
        (f'<path d="M20.5 31.5 q3 2.2 6 0 M37.5 31.5 q3 2.2 6 0" stroke="{INK}" stroke-width="1.8" fill="none" stroke-linecap="round"/>')
    return (
      # ears
      f'<path d="M9 30 L12 3 L27 17 Z" fill="{TAN}"/><path d="M55 30 L52 3 L37 17 Z" fill="{TAN}"/>'
      f'<path d="M13 23 L14 9 L22.5 17.5 Z" fill="{INNER}"/><path d="M51 23 L50 9 L41.5 17.5 Z" fill="{INNER}"/>'
      # head
      f'<path d="M9 26 C10 16 20 13 32 13 C44 13 54 16 55 26 L56 37 C56 47 46 53 32 53 C18 53 8 47 8 37 Z" fill="{TAN}"/>'
      # black side patches (temples down to jaw)
      f'<path d="M13.5 25 C16 20.5 22 20.5 25.5 24.5 C21.5 24.5 18.5 26.5 16.5 30.5 C14.8 29 13.4 27 13.5 25 Z" fill="{BLACK}"/>'
      f'<path d="M50.5 25 C48 20.5 42 20.5 38.5 24.5 C42.5 24.5 45.5 26.5 47.5 30.5 C49.2 29 50.6 27 50.5 25 Z" fill="{BLACK}"/>'
      f'<path d="M8.3 40 C9.5 46 14 50.5 20 52.6 L13.5 52.4 C10.5 49.5 8.6 45 8.3 40 Z" fill="{BLACK}"/>'
      f'<path d="M55.7 40 C54.5 46 50 50.5 44 52.6 L50.5 52.4 C53.5 49.5 55.4 45 55.7 40 Z" fill="{BLACK}"/>'
      # cream forehead blaze + eyebrow spots
      f'<path d="M30.6 15 C31.4 14.4 32.6 14.4 33.4 15 L33 28 L31 28 Z" fill="{CREAM}" opacity="0.55"/>'
      f'<ellipse cx="21.5" cy="25.5" rx="2" ry="1.1" fill="{CREAM}" opacity="0.45"/><ellipse cx="42.5" cy="25.5" rx="2" ry="1.1" fill="{CREAM}" opacity="0.45"/>'
      # cream muzzle and cheeks
      f'<path d="M17 39 C17 34.5 21.5 33 25.5 35.5 C28.5 34 30.5 33.6 32 33.6 C33.5 33.6 35.5 34 38.5 35.5 C42.5 33 47 34.5 47 39 C47 47.5 40 52.6 32 52.6 C24 52.6 17 47.5 17 39 Z" fill="{CREAM}"/>'
      + e +
      # nose + mouth
      f'<ellipse cx="32" cy="41" rx="3.6" ry="2.6" fill="{INK}"/>'
      f'<path d="M32 43.6 v2.4 M28.8 47.2 q3.2 2.2 6.4 0" stroke="{INK}" stroke-width="1.3" fill="none" stroke-linecap="round"/>'
      # collar: teal band with rust edge and silver ring
      f'<path d="M14 52 Q32 60 50 52 L50.5 56.5 Q32 64.5 13.5 56.5 Z" fill="{TEAL}"/>'
      f'<path d="M13.5 56.5 Q32 64.5 50.5 56.5 L50.7 58.6 Q32 66.6 13.3 58.6 Z" fill="{RUST}"/>'
      f'<path d="M44 57 l3 4.5 l-5 0.5 z" fill="none" stroke="#b9b4ad" stroke-width="1.3" stroke-linejoin="round"/>'
    )
def svg(inner, size=None, extra=""):
    s = f' width="{size}" height="{size}"' if size else ""
    return f'<svg{s} viewBox="0 0 64 64" aria-hidden="true">{inner}{extra}</svg>'
ACC = {
 "lead": '<path d="M24 9 L26 2 L29 6 L32 0.5 L35 6 L38 2 L40 9 Z" fill="#fbbf24"/>',
 "research": '<circle cx="23.5" cy="31" r="5.6" fill="none" stroke="#60a5fa" stroke-width="2.2"/><circle cx="40.5" cy="31" r="5.6" fill="none" stroke="#60a5fa" stroke-width="2.2"/><path d="M29.1 31 h5.8" stroke="#60a5fa" stroke-width="2.2"/>',
 "code": '<path d="M7 28 a25 25 0 0 1 50 0" stroke="#c084fc" stroke-width="3" fill="none"/><rect x="3" y="25" width="7" height="13" rx="3" fill="#c084fc"/><rect x="54" y="25" width="7" height="13" rx="3" fill="#c084fc"/>',
 "build": '<path d="M17 20 C17 8 47 8 47 20 Z" fill="#2dd4bf"/><rect x="13" y="19" width="38" height="4.5" rx="2" fill="#2dd4bf"/><rect x="30" y="9" width="4" height="10" rx="1.5" fill="#1f9e8e"/>',
 "qa": '<circle cx="49" cy="44" r="6.5" fill="rgba(163,230,53,0.18)" stroke="#a3e635" stroke-width="2.6"/><path d="M53.6 48.6 L59 54" stroke="#a3e635" stroke-width="3.4" stroke-linecap="round"/>',
 "docs": '<path d="M6 24 L20 8 L23 11 L9 27 Z" fill="#f472b6"/><path d="M6 24 L9 27 L4.5 28.5 Z" fill="#fbe9d4"/><path d="M20 8 L23 11 L24.5 9.5 L21.5 6.5 Z" fill="#9d4b7a"/>',
 "guardian": '<circle cx="32" cy="59.5" r="5.2" fill="#a16207"/><path d="M32 55 L33.4 58.2 L36.8 58.4 L34.2 60.6 L35 64 L32 62.1 L29 64 L29.8 60.6 L27.2 58.4 L30.6 58.2 Z" fill="#facc15"/><path d="M13 22 Q32 8 51 22 L49 25 Q32 15 15 25 Z" fill="#facc15" opacity="0.9"/>',
 "studio": '<ellipse cx="26" cy="15" rx="13" ry="5" fill="#818cf8" transform="rotate(-14 26 15)"/><circle cx="21" cy="10.5" r="1.8" fill="#6366f1"/><path d="M50 40 L58 30" stroke="#a16207" stroke-width="2.2" stroke-linecap="round"/><path d="M57 31 l3 -4 l1.5 1.5 l-3.5 3.5 z" fill="#818cf8"/>',
 "akita": '<path d="M17 14 L19 5 L24 10 L28 3 L32 10 L37 5 L39 14 Z" fill="#e2e8f0" stroke="#94a3b8" stroke-width="1.2"/><circle cx="28" cy="10.5" r="1.8" fill="#ef4444"/><circle cx="21.5" cy="11.5" r="1" fill="#60a5fa"/><circle cx="34.5" cy="11.5" r="1" fill="#60a5fa"/>',
 "security": '<path d="M45 40 L56 36 L58 45 C58 53 51 57 51 57 C51 57 45 53 45 45 Z" fill="#f87171" stroke="#1d1916" stroke-width="1"/>',
}
