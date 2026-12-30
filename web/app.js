// The page: joins one room with the Rust client in `pkg/` and shows it.
import { blocks, colour, initials, messagesIn, speaker, takeTicket } from './page.js';

// First of all, the ticket leaves the address bar. It is kept in no storage.
let ticket = takeTicket(location, history);

const $ = (id) => document.getElementById(id);
const NAME_KEY = 'goat-join.name';
const RETRY = [1000, 2000, 5000];
const GROUP_MS = 5 * 60 * 1000;
const TITLE = document.title;

let room = null; // the connection, once there is a ticket
let canPost = false, ended = false, sending = false;
let lastSeq = 0, unread = 0, answering = null, previous = null, day = '';
const rows = new Map(), mine = new Set();

// ---- Elements. Text from the room only ever goes into text nodes. ----

const node = (tag, className = '', ...children) => {
  const element = document.createElement(tag);
  if (className) element.className = className;
  element.append(...children);
  return element;
};
const TAGS = new Set(['p', 'h3', 'h4', 'h5', 'ul', 'ol', 'li', 'pre', 'code', 'strong', 'em', 'a']);
const build = (part) => {
  if (typeof part === 'string') return part;
  const children = part.children.map(build);
  if (!TAGS.has(part.tag)) return node('span', part.tag === 'mention' ? 'mention' : '', ...children);
  const element = node(part.tag, '', ...children);
  if (part.tag === 'a') Object.assign(element, { href: part.href, target: '_blank', rel: 'noopener noreferrer' });
  if (part.start !== undefined) element.start = part.start;
  return element;
};
const say = (id, text) => { $(id).textContent = text; $(id).hidden = !text; };
const status = (state, text) => { $('status').dataset.state = state; $('status-text').textContent = text; };

// ---- Messages ----

const log = $('log');
const atBottom = () => log.scrollHeight - log.scrollTop - log.clientHeight < 80;
const toBottom = () => { log.scrollTop = log.scrollHeight; $('jump').hidden = true; };
log.addEventListener('scroll', () => { if (atBottom()) $('jump').hidden = true; });
$('jump').addEventListener('click', toBottom);

const quote = (message) => {
  const to = message.reply_to;
  if (!to) return node('div', 'quote gone', 'Original message unavailable');
  const card = node('button', 'quote', node('span', 'quote-name', speaker(to).name), node('span', 'quote-text', String(to.excerpt ?? '')));
  card.type = 'button';
  card.title = 'Go to this message';
  card.addEventListener('click', () => {
    const row = rows.get(to.seq);
    if (!row) return;
    row.scrollIntoView({ block: 'center' });
    row.classList.remove('flash');
    requestAnimationFrame(() => row.classList.add('flash'));
  });
  return card;
};

const answer = (to) => {
  answering = to;
  $('replying').hidden = !to;
  $('replying-name').textContent = to ? to.name : '';
  $('replying-text').textContent = to ? to.text : '';
  $('text').focus();
};

const show = (message) => {
  if (rows.has(message.seq)) return false;
  const { kind, name, badge } = speaker(message);
  const at = new Date(Number(message.created_at) || 0);
  const date = at.toLocaleDateString([], { day: 'numeric', month: 'long', year: 'numeric' });
  if (date !== day) {
    log.append(node('div', 'day', date === new Date().toLocaleDateString([], { day: 'numeric', month: 'long', year: 'numeric' }) ? 'Today' : date));
    previous = null;
  }
  day = date;
  const author = JSON.stringify([kind, message.sender_id, name]);
  const follows = previous?.author === author && at - previous.at < GROUP_MS;
  previous = { author, at };

  const content = node('div', 'content');
  const row = node('article', `msg ${kind}${kind === 'person' ? '' : ' c' + colour(name)}${follows ? ' follow' : ''}${mine.has(message.seq) ? ' mine' : ''}`);
  if (follows) row.append(node('span'));
  else {
    const avatar = node('div', 'avatar', kind === 'agent' ? '✦' : initials(name));
    avatar.setAttribute('aria-hidden', 'true');
    const time = node('time', '', at.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }));
    time.title = at.toLocaleString();
    const role = kind === 'agent' && message.sender_role ? node('span', 'role', String(message.sender_role)) : '';
    content.append(node('div', 'head', node('span', 'name', name), node('span', 'badge', badge), role, time));
    row.append(avatar);
  }
  if (message.reply_to_id) content.append(quote(message));
  const text = String(message.body ?? '');
  content.append(node('div', 'body', ...blocks(text).map(build)));
  row.append(content);
  if (canPost) {
    const button = node('button', 'reply', 'Reply');
    button.type = 'button';
    button.setAttribute('aria-label', 'Reply to ' + name);
    button.addEventListener('click', () => answer({ id: String(message.id), name, text: text.slice(0, 140).replace(/\s+/g, ' ') }));
    row.append(button);
  }
  rows.set(message.seq, row);
  log.append(row);
  return true;
};

const showAll = (messages, jump) => {
  const stay = jump || atBottom();
  const added = messages.filter(show);
  if (!added.length) return added;
  $('empty').hidden = true;
  if (stay) toBottom(); else $('jump').hidden = false;
  return added;
};

// ---- Unread messages, in the title and the icon ----

const icon = node('link');
icon.rel = 'icon';
document.head.append(icon);
const drawIcon = (dot) => {
  const canvas = node('canvas'), c = canvas.getContext('2d');
  canvas.width = canvas.height = 64;
  c.fillStyle = '#0a66d8';
  c.beginPath();
  c.roundRect(2, 2, 60, 60, 14);
  c.fill();
  c.fillStyle = '#fff';
  c.font = 'bold 44px sans-serif';
  c.textAlign = 'center';
  c.fillText('#', 32, 48);
  if (dot) {
    c.fillStyle = '#ff3b30';
    c.beginPath();
    c.arc(48, 16, 15, 0, 7);
    c.fill();
  }
  icon.href = canvas.toDataURL('image/png');
};
drawIcon(false);
const count = (more) => {
  unread = more ? unread + more : 0;
  document.title = unread ? `(${unread}) ${TITLE}` : TITLE;
  drawIcon(unread > 0);
};
document.addEventListener('visibilitychange', () => { if (!document.hidden && unread) count(0); });

// ---- The connection ----

const end = (text) => {
  ended = true;
  status('off', 'Disconnected');
  if (!rows.size) $('empty').textContent = 'Not connected.';
  say('banner', text);
  $('composer').hidden = $('readonly').hidden = true;
};
const pause = (ms) => new Promise((done) => setTimeout(done, ms));

/** Reads the history, then waits for each next message, until the invitation ends. */
const follow = async () => {
  let failures = 0, live = false;
  while (!ended) {
    try {
      if (!live) canPost = await room.canPost();
      const messages = messagesIn(await room.read(lastSeq, live ? 30 : 0));
      failures = 0;
      status('live', 'Connected');
      if (!live) {
        $('access').textContent = canPost ? 'Read & post' : 'Read-only';
        $('access').hidden = false;
        $('composer').hidden = !canPost;
        $('readonly').hidden = canPost;
        $('empty').textContent = 'No messages yet.';
      }
      for (const { seq } of messages) lastSeq = Math.max(lastSeq, seq);
      const added = showAll(messages, !live);
      const others = added.filter(({ seq }) => !mine.has(seq)).length;
      if (live && document.hidden && others && !sending) count(others);
      live = true;
    } catch (error) {
      if (error.name === 'Refused') return end(error.message);
      status('retry', 'Reconnecting…');
      if (!live) $('empty').textContent = error.message;
      await pause(RETRY[Math.min(failures++, RETRY.length - 1)]);
    }
  }
};

/** Opens the room; the ticket then lives in the Rust client alone. */
const join = async (text) => {
  ticket = '';
  try {
    const client = await import('./pkg/goat_join.js');
    await client.default();
    room = new client.Room(text);
  } catch (error) {
    $('join').hidden = false;
    say('join-error', ['NoTicket', 'NoRelay'].includes(error?.name) ? error.message : 'The client could not be loaded. Reload the page, or try a current browser.');
    return;
  }
  $('join').hidden = true;
  $('meta').hidden = $('stage').hidden = false;
  follow();
};

$('join').addEventListener('submit', async (event) => {
  event.preventDefault();
  const text = $('ticket').value;
  $('ticket').value = '';
  say('join-error', '');
  $('join-button').disabled = true;
  await join(text);
  $('join-button').disabled = false;
});

// Another link opened in this tab: its ticket leaves the address bar too.
addEventListener('hashchange', () => {
  const next = takeTicket(location, history);
  if (!next) return;
  if (room) say('banner', 'This tab is already in a room. Open the other link in a new tab.');
  else join(next);
});

// ---- Writing ----

const input = $('text');
const resize = () => {
  input.style.height = 'auto';
  input.style.height = Math.min(input.scrollHeight, 160) + 'px';
};
const stored = (value) => {
  try { return value === undefined ? localStorage.getItem(NAME_KEY) : localStorage.setItem(NAME_KEY, value); } catch { return null; }
};
$('name').value = stored() ?? '';
input.addEventListener('input', resize);
input.addEventListener('keydown', (event) => {
  if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
  event.preventDefault();
  $('composer').requestSubmit();
});
$('unquote').addEventListener('click', () => answer(null));
$('composer').addEventListener('keydown', (event) => { if (event.key === 'Escape' && answering) answer(null); });
$('composer').addEventListener('submit', async (event) => {
  event.preventDefault();
  const name = $('name').value.trim(), text = input.value, to = answering;
  if (sending || !name || !text.trim()) return;
  sending = $('send').disabled = true;
  say('error', '');
  try {
    // Sent once. After a lost connection it may have arrived, so the text stays for the person.
    const [message] = messagesIn(await room.post(name, text, to?.id));
    stored(name);
    input.value = '';
    resize();
    if (to) answer(null);
    if (message) {
      mine.add(message.seq);
      rows.get(message.seq)?.classList.add('mine');
      showAll([message], true);
    }
  } catch (error) {
    if (error.name === 'Refused') end(error.message);
    else say('error', 'Not sent. ' + error.message);
  }
  sending = $('send').disabled = false;
});

if (ticket) join(ticket); else $('join').hidden = false;
