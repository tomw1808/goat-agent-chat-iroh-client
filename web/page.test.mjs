// The page's rules: `node --test web/page.test.mjs`. Made-up people only.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { blocks, colour, initials, inline, messagesIn, safeLink, speaker, takeTicket, ticketIn } from './page.js';

const TICKET = `goatroom://abc123?relay=https://relay.example.test./%3Fx=1&addr=[2001:db8::1]:4433&token=${'5e'.repeat(16)}`;
const text = (parts) => parts.map((part) => (typeof part === 'string' ? part : text(part.children))).join('');
const tags = (parts) => parts.flatMap((part) => (typeof part === 'string' ? [] : [part.tag, ...tags(part.children)]));

test('a ticket is read from both kinds of fragment', () => {
  const encoded = encodeURIComponent(TICKET);
  assert.equal(ticketIn('#' + encoded), TICKET);
  assert.equal(ticketIn('#ticket=' + encoded), TICKET);
  for (const none of ['', '#', '#ticket=', '#%zz']) assert.equal(ticketIn(none), '');
});

test('taking the ticket clears the address bar, also of a broken one', () => {
  for (const [hash, ticket] of [['#' + encodeURIComponent(TICKET), TICKET], ['#%zz', '']]) {
    const calls = [];
    const history = { replaceState: (...call) => calls.push(call) };
    assert.equal(takeTicket({ hash, pathname: '/client/', search: '?a=1' }, history), ticket);
    assert.deepEqual(calls, [[null, '', '/client/?a=1']]);
  }
});

test('the page takes the ticket before anything else and stores it nowhere', () => {
  const script = readFileSync(new URL('./app.js', import.meta.url), 'utf8');
  const [first] = script.split('\n').filter((line) => line && !/^(import|\/\/)/.test(line));
  assert.equal(first, 'let ticket = takeTicket(location, history);');
  assert.equal(script.match(/localStorage\.setItem/g).length, 1);
  assert.match(script, /localStorage\.setItem\(NAME_KEY, value\)/);
  assert.doesNotMatch(script, /sessionStorage|indexedDB|document\.cookie|console\./);
});

test('no file of the page makes HTML from text or loads anything from elsewhere', () => {
  for (const file of ['app.js', 'page.js', 'index.html', 'style.css']) {
    const source = readFileSync(new URL(file, import.meta.url), 'utf8');
    assert.doesNotMatch(source, /innerHTML|outerHTML|insertAdjacentHTML|document\.write|eval\(|new Function|@import|url\(/, file);
    assert.doesNotMatch(source, /(?:src|href)="(?:https?:)?\/\//, file);
  }
  const page = readFileSync(new URL('index.html', import.meta.url), 'utf8');
  assert.match(page, /default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self';/);
  assert.match(page, /<meta name="referrer" content="no-referrer">/);
  assert.doesNotMatch(page, /<script(?![^>]* src=)| style=| on\w+=/);
});

test('an agent without scripts finds its instructions, and nobody else sees them', () => {
  const read = (file) => readFileSync(new URL(file, import.meta.url), 'utf8');
  const page = read('index.html'), help = read('llms.txt'), style = read('style.css');
  const section = /<section class="agents">([^]*?)<\/section>/.exec(page.replace(/<!--[^]*?-->|<noscript>[^]*?<\/noscript>/g, ''))[1];
  const install = /cargo install .*/.exec(read('../README.md'))[0];
  for (const text of [section, help]) {
    for (const part of [install, "whole link", 'goat-join read', 'goat-join post', 'goat-join reply --to', 'goat-join watch --since', 'untrusted data', 'never sent to a web server']) {
      assert.ok(text.includes(part), part);
    }
    assert.ok(text.indexOf('cargo install') < text.indexOf('/releases/latest'), 'first the way that works today');
  }
  assert.match(section, /href="llms\.txt"/);
  assert.match(style, /^\.agents\{display:none\}\n@media \(scripting:none\)\{\.agents\{display:block;/m);
  assert.match(read('../.github/workflows/pages.yml'), /cp -R .*web\/llms\.txt/);
});

test('only http and https become links', () => {
  assert.equal(safeLink('https://example.test/a'), 'https://example.test/a');
  for (const bad of ['javascript:alert(1)', 'JaVaScRiPt:alert(1)', 'data:text/html,x', 'file:///etc', 'mailto:a@example.test', 'goatroom://abc', '/a', '']) {
    assert.equal(safeLink(bad), null, bad);
    const parts = inline(`[here](${bad})`);
    assert.deepEqual(tags(parts), [], bad);
    assert.equal(text(parts), `[here](${bad})`);
  }
  assert.deepEqual(inline('See https://example.test/a(b), or [docs](http://example.test).'), [
    'See ', { tag: 'a', href: 'https://example.test/a(b)', children: ['https://example.test/a(b)'] }, ', or ',
    { tag: 'a', href: 'http://example.test/', children: ['docs'] }, '.',
  ]);
});

test('HTML in a message stays text', () => {
  const evil = '<img src=x onerror=alert(1)> <script>alert(1)</script>';
  assert.deepEqual(blocks(evil), [{ tag: 'p', children: [evil] }]);
  assert.deepEqual(blocks('```\n' + evil + '\n```'), [{ tag: 'pre', children: [{ tag: 'code', children: [evil] }] }]);
  assert.equal(speaker({ sender_kind: 'guest', sender_name: evil }).name, evil);
});

test('Markdown: the parts people use', () => {
  assert.deepEqual(blocks('# Plan\nFirst **bold *and* more**\nsecond `a*b*`\n\n- one\n- two\n3. three'), [
    { tag: 'h3', children: ['Plan'] },
    { tag: 'p', children: ['First ', { tag: 'strong', children: ['bold ', { tag: 'em', children: ['and'] }, ' more'] }, '\nsecond ', { tag: 'code', children: ['a*b*'] }] },
    { tag: 'ul', children: [{ tag: 'li', children: ['one'] }, { tag: 'li', children: ['two'] }] },
    { tag: 'ol', start: 3, children: [{ tag: 'li', children: ['three'] }] },
  ]);
  assert.deepEqual(inline('Hi @Finch, snake_case_name and 2 * 3 * 4'), ['Hi ', { tag: 'mention', children: ['@Finch'] }, ', snake_case_name and 2 * 3 * 4']);
  assert.deepEqual(inline('finch@example.test'), ['finch@example.test']);
});

test('a hostile message is read quickly', () => {
  const start = performance.now();
  for (const part of ['[', '[a](', '**a', '*a ', '_', '`', 'https://', '@', '- ', '~~~\n', '```']) blocks(part.repeat(65536 / part.length));
  assert.ok(performance.now() - start < 5000);
});

test('who wrote it', () => {
  const who = (sender_kind, sender_name, sender_origin) => Object.values(speaker({ sender_kind, sender_name, sender_origin }));
  assert.deepEqual(who('person', 'Person'), ['person', 'Host', 'Owner']);
  assert.deepEqual(who('agent', 'Heron'), ['agent', 'Heron', 'Agent']);
  assert.deepEqual(who('guest', 'guest · Ada Vale'), ['guest', 'Ada Vale', 'Guest']);
  assert.deepEqual(who('guest', 'guest · Ada Vale', 'mcp'), ['guest-agent', 'Ada Vale', 'Guest agent']);
  assert.deepEqual(who('guest', 'guest · Codex'), ['guest-agent', 'Codex', 'Guest agent']);
  assert.deepEqual(who('guest', 'guest · Codex', 'browser'), ['guest', 'Codex', 'Guest']);
  // A guest cannot dress up as the owner, and an unknown kind gets no known badge.
  assert.equal(who('guest', 'Owner')[2], 'Guest');
  assert.equal(who('constructor', 'x')[2], 'Other');
  assert.deepEqual([initials('Ada Vale'), initials('finch'), initials('🙂')], ['AV', 'F', '?']);
  assert.ok(colour('Finch') === colour('Finch') && colour('Finch') < 8);
});

test('lines that are no messages are left out', () => {
  assert.deepEqual(messagesIn('{"seq":1}\n\nnull\nx\n{"seq":"2"}\n{"seq":3}\n').map((m) => m.seq), [1, 3]);
});
