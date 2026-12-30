// The page's logic without the page: nothing here touches the document or the network.
// Messages and names come from strangers. They leave here as plain data (tag names from a
// fixed list, and text), and `app.js` makes elements and text nodes of them, never HTML.

/** The ticket in `#<ticket>` or `#ticket=<ticket>`, percent-encoded; '' when there is none. */
export function ticketIn(hash) {
  const text = hash.replace(/^#/, '').replace(/^ticket=/, '');
  try { return decodeURIComponent(text).trim(); } catch { return ''; }
}

/** Takes the ticket out of the address bar and this tab's history, and returns it. */
export function takeTicket(location, history) {
  const { hash, pathname, search } = location;
  if (hash) history.replaceState(null, '', pathname + search);
  return ticketIn(hash);
}

/** The address when it is http or https, else null. */
export function safeLink(text) {
  try {
    const url = new URL(text);
    return url.protocol === 'http:' || url.protocol === 'https:' ? url.href : null;
  } catch { return null; }
}

// Every repetition has a limit, so no message can keep the page busy.
const INLINE = new RegExp([
  /`([^`\n]{1,2000})`/, // 1 code
  /\[([^\]\n]{1,500})\]\(([^\s)]{1,2000})\)/, // 2 label, 3 target
  /(https?:\/\/[^\s<>"`]{1,2000})/, // 4 bare address
  /\*\*(?=\S)([^\n]{1,1000}?)\*\*/, // 5 strong
  /(?<![\p{L}\p{N}_*])[*_](?=[^\s*_])([^*_\n]{1,1000})[*_](?![\p{L}\p{N}_*])/, // 6 emphasis
  /(?<![\p{L}\p{N}_-])(@[\p{L}\p{N}_-]{1,80})/, // 7 mention
].map((part) => part.source).join('|'), 'gu');

/** Text as a list of strings and `{ tag, children }`, `a` with `href`. */
export function inline(text, depth = 0) {
  const out = [];
  let from = 0;
  const put = (match, child, length = match[0].length) => {
    if (match.index > from) out.push(text.slice(from, match.index));
    out.push(child);
    from = match.index + length;
  };
  for (const match of text.matchAll(INLINE)) {
    const [, code, label, target, bare, strong, em, mention] = match;
    if (match.index < from) continue;
    if (code !== undefined) put(match, { tag: 'code', children: [code] });
    else if (label !== undefined) {
      // An unsafe target is no link: the text stays as it was written.
      const href = safeLink(target);
      if (href) put(match, { tag: 'a', href, children: [label] });
    } else if (bare !== undefined) {
      const address = bare.replace(/[.,;:!?'*_~\]}]{1,20}$/, '').replace(/^([^(]*)\)$/, '$1');
      const href = safeLink(address);
      if (href) put(match, { tag: 'a', href, children: [address] }, address.length);
    } else if (mention !== undefined) put(match, { tag: 'mention', children: [mention] });
    else {
      const inner = strong ?? em;
      put(match, { tag: strong === undefined ? 'em' : 'strong', children: depth < 3 ? inline(inner, depth + 1) : [inner] });
    }
  }
  if (from < text.length) out.push(text.slice(from));
  return out;
}

/** A message as blocks: `p`, `h3`–`h5`, `ul`, `ol`, `pre`. A small part of Markdown; no images. */
export function blocks(source) {
  const out = [], lines = source.split(/\r\n?|\n/);
  let paragraph = [], list = null;
  const flush = () => {
    if (paragraph.length) out.push({ tag: 'p', children: inline(paragraph.join('\n')) });
    paragraph = [];
    list = null;
  };
  for (let n = 0; n < lines.length; n++) {
    const line = lines[n];
    const fence = /^\s{0,3}(`{3,}|~{3,})[^`]*$/.exec(line);
    if (fence) {
      flush();
      const code = [];
      for (n++; n < lines.length && lines[n].trim() !== fence[1]; n++) code.push(lines[n]);
      out.push({ tag: 'pre', children: [{ tag: 'code', children: [code.join('\n')] }] });
      continue;
    }
    const heading = /^(#{1,6})\s+(.*)$/.exec(line);
    const item = /^\s*(?:[-*+]|(\d{1,9})[.)])\s+(.*)$/.exec(line);
    if (!line.trim()) flush();
    else if (heading) {
      flush();
      out.push({ tag: 'h' + (Math.min(heading[1].length, 3) + 2), children: inline(heading[2]) });
    } else if (item) {
      const tag = item[1] === undefined ? 'ul' : 'ol';
      if (list?.tag !== tag) {
        flush();
        list = { tag, children: [] };
        if (tag === 'ol') list.start = Number(item[1]);
        out.push(list);
      }
      list.children.push({ tag: 'li', children: inline(item[2]) });
    } else {
      if (list) flush();
      paragraph.push(line);
    }
  }
  flush();
  return out;
}

const BADGES = { person: 'Owner', agent: 'Agent', guest: 'Guest', 'guest-agent': 'Guest agent' };
const AGENT_NAME = /^claude$|\b(?:agent|bot|codex|copilot|claude code)\b/i;

/** Who wrote a message: `kind` and `badge` come from the engine, `name` from the writer. */
export function speaker(message) {
  let kind = Object.hasOwn(BADGES, message.sender_kind) ? message.sender_kind : 'other';
  let name = String(message.sender_name || 'Unknown');
  if (kind === 'guest') {
    name = name.replace(/^guest · /, '');
    // The engine says which door a guest used; without that, only the name can tell.
    if (message.sender_origin === 'mcp' || (!message.sender_origin && AGENT_NAME.test(name))) kind = 'guest-agent';
  } else if (kind === 'person' && name === 'Person') name = 'Host';
  return { kind, name, badge: BADGES[kind] ?? 'Other' };
}

/** One or two letters for an avatar. */
export function initials(name) {
  const words = name.split(/[^\p{L}\p{N}]+/u).filter(Boolean);
  const letters = [words[0], words.length > 1 ? words.at(-1) : ''].map((word) => Array.from(word || '')[0] || '');
  return letters.join('').toUpperCase() || '?';
}

/** One of 8 colours, the same for a name each time. */
export function colour(name) {
  let hash = 0;
  for (const letter of name) hash = (hash * 31 + letter.codePointAt(0)) >>> 0;
  return hash % 8;
}

/** Messages from the engine's lines; a line that is no message is left out. */
export function messagesIn(text) {
  return text.split('\n').filter(Boolean).flatMap((line) => {
    try {
      const message = JSON.parse(line);
      return Number.isSafeInteger(message?.seq) ? [message] : [];
    } catch { return []; }
  });
}
