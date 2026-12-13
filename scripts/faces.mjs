import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";

const palettes = [
    ["ffdab1", "f39b78", "8c2e26", "4c1b11", "d56a17", "fff459"],
    ["ffe1c6", "faac95", "ae5828", "132758", "0085cc", "6afff9"],
    ["e89f70", "ac553a", "34203e", "32224f", "964de4", "ffc8ff"],
    ["ffdbbc", "ef9a77", "182644", "103555", "008882", "9cffee"],
];

function portrait(id, mood) {
    const [light, shadow, brow, dark, iris, glint] = palettes[id];
    const striking = mood === 4, sad = mood === 3, won = mood === 2;
    const closed = won || mood === 1;
    const lash = id < 2;
    const tilt = striking ? -12 : sad ? 11 : [0, 4, -6, -4][id];
    const height = (lash ? 1 : 0.83) * (striking ? 0.91 : 1);
    const lid = striking ? 'M58 82 Q132 -25 219 -9 Q261 -6 283 39 Q239 -5 202 17 Q136 33 58 82Z'
                         : 'M59 90 Q82 -3 165 -22 Q258 -42 281 45 Q243 -11 179 4 Q96 13 59 90Z';
    const eyes = [-1, 1].map(side => `
      <g transform="scale(${side} 1)">
        <ellipse cx="232" cy="194" rx="116" ry="68" fill="url(#rosy)"/>
        <path d="M211 204l12 -17 M236 205l11 -17 M259 203l10 -16" stroke="#d4564e" opacity=".54" stroke-width="4.5" stroke-linecap="round"/>
        <g transform="translate(165 99) rotate(${tilt}) scale(1 ${height}) translate(-165 -99)">
        ${closed ? `<path d="M58 127 Q144 -24 263 78 L291 59 Q287 92 260 99 Q156 46 58 127Z" fill="#341d2b"/>` : `
          <path d="M56 92 C77 -27 231 -80 291 41 Q206 -53 56 92Z" fill="#a75044" opacity=".69"/>
          <path d="M60 91 C63 19 180 -43 254 14 Q293 72 247 161 C225 203 75 215 62 139Z" fill="url(#white)"/>
          <g clip-path="url(#eye)">
            <g transform="translate(${striking ? 146 : 155} ${striking ? 107 : 94})">
              <ellipse rx="76" ry="112" fill="#281627"/>
              <ellipse rx="68" ry="105" fill="url(#iris)"/>
              <path d="M-60 59 Q0 0 61 55 Q45 104 0 106 Q-44 105 -60 59Z" fill="#${glint}" opacity=".64"/>
              <ellipse cy="-10" rx="31" ry="66" fill="#231321"/>
              <ellipse cy="6" rx="21" ry="42" fill="#${iris}" opacity=".23"/>
              <g fill="white" transform="scale(${side} 1)">
                <ellipse cx="-24" cy="-51" rx="23" ry="25"/>
                <circle cx="14" cy="-62" r="7"/>
                <path d="M27 44l10 -11 15 9 -8 12Z M-55 32l10 -7 8 11 -11 9Z"/>
                <circle cx="12" cy="78" r="7" opacity=".64"/>
              </g>
            </g>
          </g>
          <path fill="#281420" d="${lid}"/>
          <path fill="#2f1723" d="M57 91 C65 -7 202 -72 259 2 ${lash ? 'Q282 18 308 -9 Q301 22 277 31 L305 31 Q302 46 280 49' : 'L282 25'} Q290 117 244 164 C288 39 217 -10 157 10 Q78 27 57 91Z"/>
          <path fill="#864239" d="M79 168Q115 202 204 185 Q120 212 79 168Z"/>
          ${lash ? '<path d="M226 176l22 -18 14 2 -16 5 6 8 -11 -4Z" fill="#51202a"/>' : ''}
        `}
        </g>
        <path fill="#${brow}" d="${sad ? 'M52 -112 Q153 -38 275 -60 Q143 -6 52 -112Z' : striking ? 'M53 20 C95 24 203 -149 277 -60 Q222 -123 112 15 68 33Z' : 'M57 -52 C125 -71 199 -149 274 -67 Q211 -114 133 -55 Q70 -31 57 -52Z'}"/>
      </g>`).join("");
    const mouth = won || striking || (id === 1 && !sad)
      ? `<g transform="translate(0 ${striking ? 239 : 249}) scale(${striking ? 1.08 : 0.86})">
          <path d="M-91 -14Q-5 -3 93 -25 C90 108 -64 132 -91 -14Z" fill="#431625"/>
          <path d="M-78 1Q-9 9 82 -13 C74 85 -46 112 -78 1Z" fill="#a43543"/>
          <path d="M-60 41Q-10 8 58 38 C29 88 -30 88 -60 41Z" fill="#ff7a81"/>
          <path d="M-80 -6Q-4 4 82 -14L77 1Q-2 16 -75 6Z" fill="#fff7ec"/>
        </g>`
      : sad ? '<path d="M-61 290Q-9 236 62 280Q0 259 -61 290Z" fill="#7a3131"/>'
      : '<path d="M-88 246 C-25 287 28 260 86 233 C44 275 -29 300 -88 246Z" fill="#6b2833"/><path d="M-30 282Q-5 292 17 280Q-10 300 -30 282Z" fill="#ef927b"/>';
    return `<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="-500 -500 1000 1000">
      <defs>
        <clipPath id="eye"><path d="M60 91 C63 19 180 -43 254 14 Q293 72 247 161 C225 203 75 215 62 139Z"/></clipPath>
        <radialGradient id="skin" cx=".49" cy=".65" r=".43">
          <stop stop-color="#${light}"/><stop offset=".55" stop-color="#${light}"/><stop offset="1" stop-color="#${shadow}"/>
        </radialGradient>
        <radialGradient id="rosy"><stop stop-color="#ff5c5a" stop-opacity=".56"/><stop offset="1" stop-color="#ff6565" stop-opacity="0"/></radialGradient>
        <linearGradient id="white" x2="0" y2="1"><stop stop-color="#b9a9c5"/><stop offset=".48" stop-color="#fffbf5"/></linearGradient>
        <linearGradient id="iris" x2="0" y2="1"><stop offset=".25" stop-color="#${dark}"/><stop offset=".68" stop-color="#${iris}"/><stop offset="1" stop-color="#${glint}"/></linearGradient>
      </defs>
      <rect x="-500" y="-500" width="1000" height="1000" fill="url(#skin)"/>
      ${eyes}
      <path d="M-18 172l29 11 -6 11 -13 -3Z" fill="#b86244" opacity=".78"/>
      <path d="M-18 164l23 9 -14 10Z" fill="#fff1d6"/>
      ${mouth}
    </svg>`;
}

mkdirSync("assets/faces", { recursive: true });
for (let id = 0; id < palettes.length; id++) {
    for (let mood = 0; mood < 5; mood++) {
        execFileSync("rsvg-convert", ["--output", `assets/faces/${id}-${mood}.png`], { input: portrait(id, mood) });
    }
}
