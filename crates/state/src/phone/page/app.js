(() => {
  'use strict';

  const VERSION = 1;
  const STORE = 'tafla-token';
  const BACKOFF = [1000, 2000, 4000, 8000, 15000, 30000];
  const COVER_AGAIN = [5000, 20000, 60000];
  const TAP_PATIENCE = 10000;
  const STARTS = ['play', 'pause', 'previous', 'next', 'jump', 'play_list'];
  const $ = (id) => document.getElementById(id);
  const now = () => performance.now();

  const labels = {
    connected: 'Connected',
    connecting: 'Connecting…',
    lost: 'Connection lost',
    retry: 'Try again',
    unpaired: 'Phone not paired',
    unpaired_detail: 'Scan the QR code shown in Tafla on your computer.',
    nothing: 'Nothing is playing',
    play: 'Play',
    pause: 'Pause',
    next: 'Next',
    previous: 'Previous',
    volume: 'Volume',
    position: 'Position',
    queue: 'Queue',
    queue_empty: 'The queue is empty',
    queue_more: 'and {count} more',
    busy: 'Too many phones connected',
    outdated: 'Reload the page',
    live: 'Live',
    now_playing: 'Now playing',
    library: 'Library',
    liked: 'Liked songs',
    back: 'Back',
    play_all: 'Play',
    shuffle: 'Shuffle',
    loading: 'Loading…',
    failed: 'Could not load this',
    library_empty: 'No playlists yet',
    list_empty: 'This list is empty',
    songs: '{count} songs',
    songs_one: '{count} song',
    songs_few: '',
    songs_many: '',
    songs_other: ''
  };
  const PLURALS = ['songs_one', 'songs_few', 'songs_many', 'songs_other'];
  const FALLBACK = Object.assign({}, labels);
  const WORDS = 'tafla-words';
  const ROW = 60;
  const ICONS = {
    note: 'M9 4.5v11.1a3.5 3.5 0 1 0 1.6 2.9V8.2l8-1.8v7.2a3.5 3.5 0 1 0 1.6 2.9V2z',
    heart: 'M12 20.6S3 15.2 3 9.1C3 6.3 5.200 4.2 7.800 4.2c1.800 0 3.400 1 4.200 2.500.800-1.500 2.400-2.500 4.200-2.500 2.600 0 4.800 2.100 4.800 4.900 0 6.100-9 11.500-9 11.500z',
    bars: 'M4 10h3v10H4zM10.500 4h3v16h-3zM17 13h3v7h-3z'
  };

  const ui = {};
  for (const id of ['status', 'banner', 'retry', 'player', 'cover', 'title', 'artists',
    'seek', 'elapsed', 'total', 'live', 'previous', 'play', 'next', 'icon-play', 'icon-pause',
    'volume', 'percent', 'queue-title', 'queue', 'queue-note', 'unpaired', 'unpaired-title',
    'unpaired-detail', 'announce', 'backdrop', 'browse', 'library-view', 'library-title', 'lists',
    'library-state', 'library-retry', 'list-view', 'back', 'list-tile', 'list-cover', 'list-title', 'list-count', 'play-all',
    'shuffle', 'songs', 'list-state', 'list-retry', 'toast', 'mini', 'mini-open', 'mini-cover', 'mini-title',
    'mini-artists', 'mini-play', 'mini-icon-play', 'mini-icon-pause', 'tab-now', 'tab-library',
    'tab-now-text', 'tab-library-text']) ui[id] = $(id);
  const washes = ui.backdrop.querySelectorAll('.wash');
  let wash = 0;

  let token = null;
  let socket = null;
  let ready = false;
  let conn = 'connecting';
  let attempt = 0;
  let notBefore = 0;
  let outdated = false;
  let problem = 'lost';
  let retryTimer, openTimer, ackTimer, graceTimer;
  let lastHeard = 0;
  let hiddenAt = 0;

  let got = false;
  let track = null;
  let trackKey = '';
  let playing = false;
  let loading = false;
  let duration = 0;
  let rate = 1;
  let basePosition = 0;
  let baseAt = 0;
  let overran = false;
  let can = {};
  let reportedVolume = 0;
  let volume = 0;
  let wantPlay = null;
  let wantVolume = null;
  let queue = null;
  let more = 0;
  let queueDrawn = '';
  let coverKey = null;

  let view = 'now';
  let meta = null;
  let library = null;
  let libraryAsked = false;
  let libraryDrawn = '';
  let list = null;
  let listKey = null;
  let playingList = null;
  let playingItem;
  let openedRow = null;
  let openSentAt = -1000;
  let openTimerList;
  let toastTimer;
  let frame = 0;
  const rows = new Map();
  const scrolls = {};

  let seekHold = null;
  let seekKey = false;
  let seekVoid = false;
  let volumeHold = null;
  let volumeSentAt = -1000;
  let volumeSent = null;
  let volumeTimer;

  const readStore = () => {
    try { return localStorage.getItem(STORE); } catch (e) { return null; }
  };
  const writeStore = (value) => {
    try {
      if (value === null) localStorage.removeItem(STORE);
      else localStorage.setItem(STORE, value);
    } catch (e) {}
  };

  function useWords(words, lang) {
    Object.assign(labels, FALLBACK);
    for (const name of PLURALS) labels[name] = '';
    for (const name in labels) {
      const value = words && words[name];
      if (typeof value === 'string' && value) labels[name] = value;
    }
    if (typeof lang === 'string' && /^[A-Za-z]{2,3}(-[A-Za-z0-9]+)*$/.test(lang)) {
      document.documentElement.lang = lang;
    }
  }

  function recallWords() {
    try {
      const kept = JSON.parse(localStorage.getItem(WORDS));
      if (kept && kept.labels) useWords(kept.labels, kept.lang);
    } catch (e) {}
  }

  function takeToken() {
    const fragment = location.hash.slice(1);
    if (!fragment) return false;
    history.replaceState(history.state, '', location.pathname + location.search);
    if (!/^[A-Za-z0-9_-]{16,256}$/.test(fragment)) return false;
    token = fragment;
    writeStore(token);
    return true;
  }

  const clamp = (value, low, high) => Math.min(high, Math.max(low, value));
  const number = (value) => (typeof value === 'number' && isFinite(value) ? Math.max(0, value) : 0);
  const text = (value) => (typeof value === 'string' ? value : '');
  const isPlaying = () => (wantPlay === null ? playing : wantPlay.value);

  function position() {
    let value = basePosition;
    if (ready && isPlaying() && !loading) value += (now() - baseAt) * rate;
    return duration ? Math.min(value, duration) : value;
  }

  function freeze() {
    basePosition = position();
    baseAt = now();
  }

  function clockText(ms) {
    const s = Math.floor(ms / 1000);
    const h = Math.floor(s / 3600);
    const m = Math.floor(s / 60) % 60;
    const rest = String(s % 60).padStart(2, '0');
    return h ? h + ':' + String(m).padStart(2, '0') + ':' + rest : m + ':' + rest;
  }

  function spokenTime(ms) {
    const s = Math.floor(ms / 1000);
    const parts = [[Math.floor(s / 3600), 'hour'], [Math.floor(s / 60) % 60, 'minute'], [s % 60, 'second']];
    return parts.filter((part, i) => part[0] || i === 2).map(([value, unit]) => {
      try {
        return new Intl.NumberFormat(document.documentElement.lang, { style: 'unit', unit, unitDisplay: 'long' }).format(value);
      } catch (e) {
        return value + ' ' + unit;
      }
    }).join(' ');
  }

  function setFill(input) {
    const span = input.max - input.min;
    input.style.setProperty('--f', span ? (input.value - input.min) / span : 0);
    input.style.setProperty('--edge', input.disabled && input.value === input.min ? '0px' : '6px');
  }

  function paintTime(forceSpoken) {
    const seek = ui.seek;
    const held = seekHold !== null || seekKey;
    const known = got && track !== null;
    if (!held) {
      seek.max = String(Math.max(1, Math.floor(duration / 1000)));
      seek.value = String(duration ? Math.floor(position() / 1000) : 0);
      setFill(seek);
    }
    const shown = held ? seek.value * 1000 : position();
    const elapsed = known && duration ? clockText(shown) : '';
    if (ui.elapsed.textContent !== elapsed) ui.elapsed.textContent = elapsed;
    if (forceSpoken || document.activeElement !== seek) {
      const spoken = !known ? '' : duration ? spokenTime(shown) + ' / ' + spokenTime(duration)
        : loading ? labels.loading : labels.live;
      if (seek.getAttribute('aria-valuetext') !== spoken) seek.setAttribute('aria-valuetext', spoken);
    }
  }

  function paintVolume() {
    const input = ui.volume;
    if (volumeHold === null) {
      input.value = String(Math.round(volume * 100));
    }
    setFill(input);
    const percent = got ? input.value + '%' : '';
    ui.percent.textContent = percent;
    input.setAttribute('aria-valuetext', percent);
  }

  function render() {
    const enabled = conn === 'ready' && got;
    const unpaired = conn === 'unpaired';
    document.body.dataset.conn = conn;
    const status = conn === 'ready' ? labels.connected : conn === 'connecting' ? labels.connecting
      : conn === 'lost' ? labels[problem] : labels.unpaired;
    if (ui.status.textContent !== status) ui.status.textContent = status;
    ui.banner.hidden = conn !== 'lost';
    ui.retry.textContent = labels.retry;
    ui.player.hidden = unpaired || view !== 'now';
    ui.browse.hidden = unpaired || view === 'now';
    ui.unpaired.hidden = !unpaired;
    ui['unpaired-title'].textContent = labels.unpaired;
    ui['unpaired-detail'].textContent = labels.unpaired_detail;

    const title = !got ? '' : track ? track.title : labels.nothing;
    const artists = got && track ? track.artists : '';
    if (ui.title.textContent !== title) ui.title.textContent = title;
    if (ui.artists.textContent !== artists) ui.artists.textContent = artists;

    const key = got && track ? track.cover : null;
    if (key !== coverKey) {
      coverKey = key;
      ui.cover.hidden = true;
      if (key) ui.cover.src = '/cover/' + key;
      else ui.cover.removeAttribute('src');
      showWash(key);
      ui['mini-cover'].hidden = true;
      if (key) ui['mini-cover'].src = '/cover/' + key;
      else ui['mini-cover'].removeAttribute('src');
    }

    const live = got && track !== null && !duration && !loading;
    ui.total.textContent = live ? labels.live : got && track && duration ? clockText(duration) : '';
    ui.live.toggleAttribute('hidden', !live);
    ui.seek.disabled = !(enabled && track && duration && can.seek);
    ui.seek.setAttribute('aria-label', labels.position);

    const on = isPlaying();
    const playable = typeof can.play === 'boolean' ? can.play : track !== null;
    ui.play.disabled = !(enabled && (on || playable));
    ui.play.setAttribute('aria-label', on ? labels.pause : labels.play);
    ui.play.classList.toggle('busy', enabled && loading);
    ui['icon-play'].toggleAttribute('hidden', on);
    ui['icon-pause'].toggleAttribute('hidden', !on);
    ui.previous.disabled = !(enabled && can.previous);
    ui.next.disabled = !(enabled && can.next);
    ui.previous.setAttribute('aria-label', labels.previous);
    ui.next.setAttribute('aria-label', labels.next);

    ui.volume.disabled = !(enabled && can.volume);
    ui.volume.setAttribute('aria-label', labels.volume);

    ui['queue-title'].textContent = labels.queue;
    renderQueue(enabled);
    paintTime(false);
    paintVolume();
    renderBrowse(enabled);
  }

  function showWash(key) {
    if (!key) {
      for (const image of washes) image.classList.remove('on');
      return;
    }
    const next = washes[1 - wash];
    next.onload = () => {
      if (coverKey !== key) return;
      washes[wash].classList.remove('on');
      next.classList.add('on');
      wash = 1 - wash;
    };
    next.onerror = () => {
      for (const image of washes) image.classList.remove('on');
    };
    next.src = '/cover/' + key;
  }

  function sizeWash() {
    document.documentElement.style.setProperty('--wash', String(Math.ceil(Math.max(innerWidth, innerHeight) * 1.7 / 48)));
  }

  function songCount(count) {
    let form = 'other';
    try { form = new Intl.PluralRules(document.documentElement.lang).select(count); } catch (e) {}
    return (labels['songs_' + form] || labels.songs).replace('{count}', String(count));
  }

  function icon(name, className) {
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('viewBox', '0 0 24 24');
    svg.setAttribute('aria-hidden', 'true');
    if (className) svg.setAttribute('class', className);
    const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
    path.setAttribute('d', ICONS[name]);
    svg.append(path);
    return svg;
  }

  function words(title, artists) {
    const box = document.createElement('span');
    box.className = 'words';
    for (const [name, value] of [['t', title], ['a', artists]]) {
      const span = document.createElement('span');
      span.className = name;
      span.dir = 'auto';
      span.textContent = value;
      box.append(span);
    }
    return box;
  }

  const observer = 'IntersectionObserver' in window ? new IntersectionObserver((entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      observer.unobserve(entry.target);
      entry.target.src = '/cover/' + entry.target.dataset.key;
    }
  }, { rootMargin: '240px' }) : null;

  function coverFailed(image, tried) {
    image.hidden = true;
    if (!observer || tried >= COVER_AGAIN.length) return;
    setTimeout(() => {
      if (!image.isConnected) return;
      image.removeAttribute('src');
      image.hidden = false;
      observer.observe(image);
    }, COVER_AGAIN[tried]);
  }

  function renderBrowse(enabled) {
    const on = isPlaying();
    const mini = view !== 'now' && conn !== 'unpaired' && got && track !== null;
    ui.mini.hidden = !mini;
    document.body.classList.toggle('with-mini', mini);
    if (ui['mini-title'].textContent !== (track ? track.title : '')) ui['mini-title'].textContent = track ? track.title : '';
    if (ui['mini-artists'].textContent !== (track ? track.artists : '')) ui['mini-artists'].textContent = track ? track.artists : '';
    ui['mini-play'].disabled = ui.play.disabled;
    ui['mini-play'].setAttribute('aria-label', on ? labels.pause : labels.play);
    ui['mini-icon-play'].toggleAttribute('hidden', on);
    ui['mini-icon-pause'].toggleAttribute('hidden', !on);

    ui['tab-now-text'].textContent = labels.now_playing;
    ui['tab-library-text'].textContent = labels.library;
    for (const [tab, selected] of [[ui['tab-now'], view === 'now'], [ui['tab-library'], view !== 'now']]) {
      tab.setAttribute('aria-selected', String(selected));
      tab.tabIndex = selected ? 0 : -1;
    }

    ui['library-view'].hidden = view !== 'library';
    ui['list-view'].hidden = view !== 'list';
    ui['library-title'].textContent = labels.library;
    if (view === 'library') renderLibrary(enabled);
    if (view === 'list') renderList(enabled);
  }

  function renderLibrary(enabled) {
    const signature = JSON.stringify([library && library.items, document.documentElement.lang, labels.liked, labels.songs]);
    if (signature !== libraryDrawn) {
      libraryDrawn = signature;
      const focused = ui.lists.contains(document.activeElement) ? document.activeElement.dataset.id : null;
      if (observer) observer.disconnect();
      const all = document.createDocumentFragment();
      let again = null;
      for (const item of library ? library.items : []) {
        const row = document.createElement('li');
        const button = document.createElement('button');
        button.type = 'button';
        button.className = 'row';
        button.dataset.id = item.id;
        const tile = document.createElement('span');
        const liked = item.kind === 'liked';
        tile.className = liked ? 'tile liked' : 'tile';
        tile.append(icon(liked ? 'heart' : 'note'));
        if (item.cover && !liked) {
          const image = document.createElement('img');
          image.alt = '';
          image.hidden = true;
          image.dataset.key = item.cover;
          image.addEventListener('load', () => { image.hidden = false; });
          let tried = 0;
          image.addEventListener('error', () => coverFailed(image, tried++));
          if (observer) {
            image.hidden = false;
            observer.observe(image);
          } else image.src = '/cover/' + item.cover;
          tile.append(image);
        }
        button.append(tile, words(item.title || (liked ? labels.liked : ''), item.count === null ? '' : songCount(item.count)));
        row.append(button);
        all.append(row);
        if (item.id === focused) again = button;
      }
      ui.lists.textContent = '';
      ui.lists.append(all);
      if (again) again.focus({ preventScroll: true });
    }
    ui['library-retry'].textContent = labels.retry;
    ui['library-retry'].hidden = !(library && library.failed);
    ui['library-retry'].disabled = !enabled;
    let note = '';
    if (library && library.failed) note = labels.failed;
    else if (!library || (library.loading && !library.items.length)) note = labels.loading;
    else if (!library.items.length) note = labels.library_empty;
    else if (library.more) note = labels.queue_more.replace('{count}', String(library.more));
    if (ui['library-state'].textContent !== note) ui['library-state'].textContent = note;
  }

  function renderList(enabled) {
    const about = library && list && library.items.find((item) => item.id === list.id) || meta;
    const liked = about && about.kind === 'liked';
    const title = about ? about.title || (liked ? labels.liked : '') : '';
    if (ui['list-title'].textContent !== title) ui['list-title'].textContent = title;
    const total = list && list.total !== null ? list.total : about ? about.count : null;
    ui['list-count'].textContent = typeof total === 'number' ? songCount(total) : '';
    const key = about && !liked && about.cover ? about.cover : null;
    if (key !== listKey) {
      listKey = key;
      ui['list-cover'].hidden = true;
      if (key) ui['list-cover'].src = '/cover/' + key;
      else ui['list-cover'].removeAttribute('src');
    }
    ui['list-tile'].classList.toggle('liked', !!liked);
    ui['list-tile'].querySelector('svg').replaceChildren(...icon(liked ? 'heart' : 'note').childNodes);
    ui.back.setAttribute('aria-label', labels.back);
    ui['play-all'].setAttribute('aria-label', labels.play_all);
    ui.shuffle.setAttribute('aria-label', labels.shuffle);
    const full = !!list && list.items.length > 0 && !list.waits;
    ui['play-all'].disabled = !(enabled && full);
    ui.shuffle.disabled = !(enabled && full);
    let note = '';
    if (!list || list.failed) note = labels.failed;
    else if (!list.items.length) note = list.done ? labels.list_empty : labels.loading;
    else if (list.pending !== null && !list.buffer) note = labels.loading;
    if (ui['list-state'].textContent !== note) ui['list-state'].textContent = note;
    ui['list-retry'].textContent = labels.retry;
    ui['list-retry'].hidden = !(list && list.failed);
    renderSongs(enabled);
  }

  function songRow(item, index) {
    const row = document.createElement('li');
    const button = document.createElement('button');
    button.type = 'button';
    button.className = item.playable ? 'row' : 'row unplayable';
    button.dataset.index = String(index);
    const length = document.createElement('span');
    length.className = 'd';
    length.textContent = item.duration ? clockText(item.duration) : '';
    button.setAttribute('aria-label',
      [item.title, item.artists, item.duration ? spokenTime(item.duration) : ''].filter(Boolean).join(', '));
    button.append(words(item.title, item.artists), length);
    row.append(button);
    row.style.top = index * ROW + 'px';
    return { row, button, item, mark: null };
  }

  const sameSong = (a, b) => a.title === b.title && a.artists === b.artists && a.duration === b.duration && a.playable === b.playable;

  function renderSongs(enabled) {
    const count = list ? list.items.length : 0;
    ui.songs.style.height = count * ROW + 'px';
    const top = ui.songs.getBoundingClientRect().top;
    const first = clamp(Math.floor(-top / ROW) - 8, 0, count);
    const last = clamp(Math.ceil((innerHeight - top) / ROW) + 8, 0, count);
    const focused = ui.songs.contains(document.activeElement) ? Number(document.activeElement.dataset.index) : -1;
    for (const [index, entry] of rows) {
      const item = list && list.items[index];
      if ((index < first || index >= last) && index !== focused || !item || !sameSong(entry.item, item)) {
        entry.row.remove();
        rows.delete(index);
      } else entry.item = item;
    }
    const current = !!list && playingList === list.id && track !== null;
    let before = null;
    for (let index = last - 1; index >= first; index--) {
      let entry = rows.get(index);
      if (!entry) {
        entry = songRow(list.items[index], index);
        rows.set(index, entry);
        ui.songs.insertBefore(entry.row, before);
      }
      before = entry.row;
    }
    const total = list && list.total !== null ? list.total : -1;
    for (const [index, entry] of rows) {
      const { item, button, row } = entry;
      if (list.tap && list.tap.index === index) button.classList.add('going');
      row.setAttribute('aria-setsize', String(total));
      row.setAttribute('aria-posinset', String(Number(button.dataset.index) + 1));
      button.disabled = !(enabled && item.playable);
      const now = current && (playingItem === undefined
        ? item.title === track.title && item.artists === track.artists
        : item.id === playingItem);
      if (now && !entry.mark) {
        button.setAttribute('aria-current', 'true');
        entry.mark = icon('bars', 'mark');
        button.insertBefore(entry.mark, button.lastChild);
      } else if (!now && entry.mark) {
        button.removeAttribute('aria-current');
        entry.mark.remove();
        entry.mark = null;
      }
    }
    if (list && list.more && list.pending === null && !list.buffer && !list.failed && count - last < 40) ask(count);
  }

  function ask(offset) {
    if (!ready || !list) return;
    const target = list;
    target.pending = offset;
    target.asked = true;
    clearTimeout(openTimerList);
    openTimerList = setTimeout(() => {
      if (list !== target || !send({ type: 'open', id: target.id, offset }, true)) return;
      openSentAt = now();
    }, Math.max(0, openSentAt + 100 - now()));
  }

  function ensureData() {
    if (!ready || view === 'now') return;
    if (!libraryAsked) libraryAsked = send({ type: 'library' }, true);
    if (view === 'list' && list && !list.asked && !list.waits) ask(0);
  }

  const newList = (id) => ({ id, items: [], total: null, more: false, pending: null, asked: false, waits: false, done: false, failed: false, buffer: null, want: 0, tap: null });

  function readAgain(waits) {
    clearTimeout(openTimerList);
    list.asked = false;
    list.waits = waits;
    list.failed = false;
    list.pending = null;
    list.buffer = list.items.length ? [] : null;
    list.want = list.items.length;
  }

  function takeLibrary(message) {
    library = {
      loading: !!message.loading,
      failed: !!message.failed,
      more: Math.floor(number(message.more)),
      items: (Array.isArray(message.items) ? message.items : []).slice(0, 500)
        .filter((item) => item && typeof item.id === 'string')
        .map((item) => ({
          id: item.id,
          kind: item.kind === 'liked' ? 'liked' : 'playlist',
          title: text(item.title),
          count: typeof item.count === 'number' ? Math.floor(number(item.count)) : null,
          cover: typeof item.cover === 'string' && /^[0-9a-f]{32}$/.test(item.cover) ? item.cover : null
        }))
    };
    if (list && (!library.loading || library.items.some((item) => item.id === list.id))) list.waits = false;
  }

  function takeList(message) {
    if (!list || message.id !== list.id || message.loading) return;
    if (message.failed) {
      if (library && library.loading) {
        readAgain(true);
      } else if (list.items.length || list.buffer) {
        list = null;
        toast(labels.failed);
        if (view === 'list') history.back();
      } else {
        list.failed = true;
        list.pending = null;
      }
      return;
    }
    const items = (Array.isArray(message.items) ? message.items : []).slice(0, 100)
      .filter((item) => item && typeof item.id === 'string')
      .map((item) => ({ id: item.id, title: text(item.title), artists: text(item.artists), duration: number(item.duration_ms), playable: item.playable !== false }));
    const offset = Math.floor(number(message.offset));
    const into = list.buffer || list.items;
    if (offset > into.length) return;
    into.length = offset;
    into.push(...items);
    list.total = typeof message.total === 'number' ? Math.floor(number(message.total)) : null;
    list.more = !!message.more && items.length > 0;
    list.pending = null;
    list.failed = false;
    if (list.buffer) {
      if (list.buffer.length < list.want && list.more) return ask(list.buffer.length);
      list.items = list.buffer;
      list.buffer = null;
    }
    list.done = true;
  }

  function followTap() {
    const tap = list && list.tap;
    if (!tap || !ready) return;
    const item = (list.buffer || list.items)[tap.index];
    if (!item && list.buffer) return;
    list.tap = null;
    if (!item || !sameSong(item, tap.item) || !send({ type: 'play_from', id: list.id, item: item.id }, true)) clearGoing();
  }

  function dropTap() {
    if (!list || !list.tap) return;
    list.tap = null;
    clearGoing();
  }

  function toast(message) {
    clearTimeout(toastTimer);
    ui.toast.textContent = message;
    ui.toast.hidden = false;
    toastTimer = setTimeout(() => { ui.toast.hidden = true; }, 3500);
  }

  function show(state) {
    const next = state && (state.v === 'library' || (state.v === 'list' && typeof state.id === 'string')) ? state.v : 'now';
    const from = view;
    scrolls[from] = window.scrollY;
    view = next;
    if (view === 'list') {
      meta = state;
      if (!list || list.id !== state.id) {
        list = newList(state.id);
        for (const [, entry] of rows) entry.row.remove();
        rows.clear();
      }
    }
    const inTabs = document.activeElement && document.activeElement.getAttribute('role') === 'tab';
    render();
    ensureData();
    window.scrollTo(0, scrolls[view] || 0);
    if (view === 'list') renderSongs(conn === 'ready' && got);
    if (inTabs || from === view) return;
    let target = null;
    if (view === 'list') target = ui['list-title'];
    else if (view === 'library') {
      target = from === 'list' && openedRow
        ? [...ui.lists.querySelectorAll('button')].find((button) => button.dataset.id === openedRow) : null;
      target = target || ui['library-title'];
    } else target = ui['tab-now'];
    target.focus({ preventScroll: true });
  }

  const depth = () => (history.state && history.state.d) || 0;

  function push(state) {
    history.pushState(state, '');
    show(state);
  }

  function goNow() {
    if (view === 'now') return;
    if (depth()) history.go(-depth());
    else {
      history.replaceState({ v: 'now', d: 0 }, '');
      show(history.state);
    }
  }

  function goLibrary() {
    if (view === 'now') {
      push({ v: 'library', d: depth() + 1 });
    } else if (view === 'list') history.back();
  }

  function openList(id) {
    const item = library && library.items.find((entry) => entry.id === id);
    if (!item) return;
    openedRow = id;
    list = null;
    scrolls.list = 0;
    push({ v: 'list', d: depth() + 1, id, kind: item.kind, title: item.title, count: item.count, cover: item.cover });
  }

  function renderQueue(enabled) {
    const queueList = ui.queue;
    const signature = JSON.stringify([queue, document.documentElement.lang]);
    if (signature !== queueDrawn) {
      queueDrawn = signature;
      const focused = queueList.contains(document.activeElement) ? document.activeElement.dataset.id : null;
      const all = document.createDocumentFragment();
      let again = null;
      for (const item of queue || []) {
        const row = document.createElement('li');
        const button = document.createElement('button');
        button.type = 'button';
        button.className = 'row';
        button.dataset.id = item.id;
        const length = document.createElement('span');
        length.className = 'd';
        length.textContent = item.duration ? clockText(item.duration) : '';
        button.setAttribute('aria-label',
          [item.title, item.artists, item.duration ? spokenTime(item.duration) : ''].filter(Boolean).join(', '));
        button.append(words(item.title, item.artists), length);
        row.append(button);
        all.append(row);
        if (item.id === focused && !again) again = button;
      }
      queueList.textContent = '';
      queueList.append(all);
      if (again) again.focus({ preventScroll: true });
    }
    for (const button of queueList.querySelectorAll('button')) button.disabled = !enabled;
    let note = '';
    if (queue && !queue.length && !more) note = labels.queue_empty;
    else if (queue && more) note = labels.queue_more.replace('{count}', String(more));
    ui['queue-note'].textContent = note;
    ui['queue-note'].hidden = !note;
  }

  function applyTheme(theme) {
    if (!theme || typeof theme !== 'object') return;
    const root = document.documentElement;
    const colour = (name) => (typeof theme[name] === 'string' && /^#[0-9a-fA-F]{6}$/.test(theme[name]) ? theme[name] : null);
    for (const name of ['background', 'surface', 'accent', 'on_accent']) {
      const value = colour(name);
      if (!value) continue;
      root.style.setProperty('--' + name.replace('_', '-'), value);
      if (name === 'background') document.querySelector('meta[name="theme-color"]').content = value;
    }
    if (typeof theme.dark === 'boolean') {
      const scheme = theme.dark ? 'dark' : 'light';
      root.dataset.scheme = scheme;
      root.style.colorScheme = scheme;
      document.querySelector('meta[name="color-scheme"]').content = scheme;
    }
    root.dataset.glass = theme.glass === false ? 'off' : 'on';
  }

  function welcome(message) {
    ready = true;
    conn = 'ready';
    problem = 'lost';
    attempt = 0;
    baseAt = now();
    clearTimeout(openTimer);
    clearTimeout(graceTimer);
    useWords(message.labels, message.lang);
    try { localStorage.setItem(WORDS, JSON.stringify({ lang: message.lang, labels: message.labels })); } catch (e) {}
    applyTheme(message.theme);
    libraryAsked = false;
    if (list) readAgain(false);
  }

  function takeState(message) {
    const raw = message.track;
    const before = trackKey;
    const had = got;
    got = true;
    track = raw && typeof raw === 'object' ? {
      title: text(raw.title),
      artists: text(raw.artists),
      cover: typeof raw.cover === 'string' && /^[0-9a-f]{32}$/.test(raw.cover) ? raw.cover : null
    } : null;
    playing = !!message.playing;
    loading = !!message.loading;
    duration = number(message.duration_ms);
    rate = number(message.rate) || 1;
    basePosition = number(message.position_ms);
    baseAt = now();
    overran = false;
    can = message.can || {};
    playingList = typeof message.list === 'string' ? message.list : null;
    playingItem = message.item;
    if (wantPlay && wantPlay.value === playing) dropWantPlay();
    reportedVolume = clamp(number(message.volume), 0, 1);
    if (wantVolume && Math.abs(wantVolume.value - reportedVolume) < 0.006) dropWantVolume();
    if (!wantVolume) volume = reportedVolume;
    trackKey = track ? JSON.stringify([track.title, track.artists, duration]) : '';
    if (had && before !== trackKey) {
      ui.announce.textContent = track ? [track.title, track.artists].filter(Boolean).join(', ') : labels.nothing;
    }
    clearGoing();
  }

  function takeQueue(message) {
    queue = (Array.isArray(message.items) ? message.items : []).slice(0, 100)
      .filter((item) => item && typeof item.id === 'string')
      .map((item) => ({ id: item.id, title: text(item.title), artists: text(item.artists), duration: number(item.duration_ms) }));
    more = Math.floor(number(message.more));
    clearGoing();
  }

  function clearGoing() {
    for (const button of document.querySelectorAll('.going')) button.classList.remove('going');
  }

  function receive(event) {
    let message;
    try { message = JSON.parse(event.data); } catch (e) { return; }
    if (!message || typeof message !== 'object') return;
    lastHeard = now();
    clearTimeout(ackTimer);
    ackTimer = undefined;
    if (message.type === 'welcome') {
      if (message.version !== VERSION) return closed(4426);
      welcome(message);
    } else if (!ready) return;
    else if (message.type === 'state') takeState(message);
    else if (message.type === 'queue') takeQueue(message);
    else if (message.type === 'theme') applyTheme(message.theme);
    else if (message.type === 'library') takeLibrary(message);
    else if (message.type === 'list') {
      takeList(message);
      followTap();
    } else return;
    render();
    ensureData();
  }

  function drop() {
    freeze();
    ready = false;
    clearTimeout(openTimer);
    clearTimeout(ackTimer);
    clearTimeout(volumeTimer);
    ackTimer = undefined;
    volumeTimer = undefined;
    dropWantPlay();
    dropWantVolume();
    dropTap();
    volume = reportedVolume;
    releaseSliders();
    if (!socket) return;
    const old = socket;
    socket = null;
    old.onopen = old.onmessage = old.onclose = null;
    old.close();
  }

  function connect() {
    clearTimeout(retryTimer);
    if (socket || conn === 'unpaired' || !token || document.hidden) return;
    const sent = token;
    try { socket = new WebSocket('ws://' + location.host + '/ws'); } catch (e) { return closed(1006); }
    socket.onopen = () => socket.send(JSON.stringify({ type: 'hello', version: VERSION, token: sent }));
    socket.onmessage = receive;
    socket.onclose = (event) => closed(event.code, sent);
    openTimer = setTimeout(() => closed(1006), 8000);
  }

  function closed(code, sent) {
    drop();
    clearTimeout(graceTimer);
    clearTimeout(retryTimer);
    if (code === 4401) {
      const stored = readStore();
      if (stored && stored !== sent) {
        token = stored;
        connect();
        return;
      }
      if (stored === sent) writeStore(null);
      token = null;
      conn = 'unpaired';
    } else {
      conn = 'lost';
      problem = code === 4429 ? 'busy' : code === 4426 ? 'outdated' : 'lost';
      if (code === 4426) {
        outdated = true;
      } else {
        let wait = BACKOFF[Math.min(attempt++, BACKOFF.length - 1)];
        if (code === 4429) {
          wait = 30000 + Math.random() * 5000;
          notBefore = now() + wait;
        }
        retryTimer = setTimeout(connect, wait);
      }
    }
    render();
  }

  function refresh() {
    if (conn === 'unpaired' || outdated || now() < notBefore) {
      if (conn === 'lost' && !outdated && !socket) {
        clearTimeout(retryTimer);
        retryTimer = setTimeout(connect, Math.max(0, notBefore - now()));
      }
      return;
    }
    if (socket && socket.readyState === WebSocket.CONNECTING) return;
    drop();
    attempt = 0;
    clearTimeout(graceTimer);
    if (conn === 'ready') {
      graceTimer = setTimeout(() => {
        if (!ready && conn === 'ready') {
          conn = 'connecting';
          render();
        }
      }, 1500);
    }
    connect();
    render();
  }

  function restart() {
    outdated = false;
    notBefore = 0;
    attempt = 0;
    drop();
    conn = 'connecting';
    render();
    connect();
  }

  function send(message, expectReply) {
    if (!ready || !socket || socket.readyState !== WebSocket.OPEN) return false;
    if (STARTS.includes(message.type)) dropTap();
    socket.send(JSON.stringify(message));
    if (expectReply && ackTimer === undefined) ackTimer = setTimeout(ping, 2000);
    return true;
  }

  function ping() {
    ackTimer = undefined;
    if (document.hidden || !send({ type: 'ping' })) return;
    ackTimer = setTimeout(() => closed(1006), 5000);
  }

  function dropWantPlay() {
    if (wantPlay) clearTimeout(wantPlay.timer);
    wantPlay = null;
  }

  function dropWantVolume() {
    if (wantVolume) clearTimeout(wantVolume.timer);
    wantVolume = null;
  }

  function togglePlay() {
    const value = !isPlaying();
    if (!send({ type: value ? 'play' : 'pause' }, true)) return;
    freeze();
    dropWantPlay();
    wantPlay = {
      value,
      timer: setTimeout(() => {
        freeze();
        wantPlay = null;
        render();
      }, 3000)
    };
    render();
  }

  function flushVolume() {
    clearTimeout(volumeTimer);
    volumeTimer = undefined;
    if (!wantVolume || wantVolume.value === volumeSent) return;
    if (send({ type: 'volume', level: wantVolume.value }, Math.abs(wantVolume.value - reportedVolume) >= 0.006)) {
      volumeSent = wantVolume.value;
      volumeSentAt = now();
    }
  }

  function changeVolume() {
    const value = ui.volume.value / 100;
    if (!wantVolume) volumeSent = null;
    dropWantVolume();
    volume = value;
    wantVolume = {
      value,
      timer: setTimeout(function settle() {
        if (volumeHold !== null) {
          wantVolume.timer = setTimeout(settle, 800);
          return;
        }
        wantVolume = null;
        volume = reportedVolume;
        paintVolume();
      }, 900)
    };
    paintVolume();
    const wait = volumeSentAt + 100 - now();
    if (wait <= 0) flushVolume();
    else if (volumeTimer === undefined) volumeTimer = setTimeout(flushVolume, wait);
  }

  function commitSeek() {
    if (seekVoid) return;
    const stale = seekHold !== null && seekHold.track !== trackKey;
    const value = ui.seek.value * 1000;
    seekHold = null;
    if (!stale && send({ type: 'seek', position_ms: Math.round(value) }, true)) {
      basePosition = value;
      baseAt = now();
      overran = false;
    }
    paintTime(true);
  }

  function releaseSliders() {
    const held = seekHold !== null || seekKey || volumeHold !== null;
    if (seekHold !== null || seekKey) seekVoid = true;
    seekHold = null;
    seekKey = false;
    volumeHold = null;
    if (held) {
      paintTime(false);
      paintVolume();
    }
  }

  const SLIDER_KEYS = ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'PageUp', 'PageDown', 'Home', 'End'];

  ui.seek.addEventListener('pointerdown', () => {
    seekVoid = false;
    seekHold = { track: trackKey };
  });
  ui.seek.addEventListener('pointerup', () => setTimeout(() => {
    if (seekHold !== null) {
      seekHold = null;
      paintTime(false);
    }
  }, 0));
  ui.seek.addEventListener('pointercancel', () => {
    seekVoid = true;
    setTimeout(() => { seekVoid = false; }, 500);
    seekHold = null;
    paintTime(false);
  });
  ui.seek.addEventListener('keydown', (event) => {
    if (!SLIDER_KEYS.includes(event.key)) return;
    seekVoid = false;
    if (!seekKey) seekHold = { track: trackKey };
    seekKey = true;
  });
  const endSeekKey = () => {
    if (!seekKey) return;
    seekKey = false;
    commitSeek();
  };
  ui.seek.addEventListener('keyup', endSeekKey);
  ui.seek.addEventListener('blur', endSeekKey);
  ui.seek.addEventListener('focus', () => paintTime(true));
  ui.seek.addEventListener('input', () => {
    setFill(ui.seek);
    paintTime(true);
  });
  ui.seek.addEventListener('change', () => {
    if (!seekKey) commitSeek();
  });

  ui.volume.addEventListener('pointerdown', () => {
    volumeHold = { before: ui.volume.value };
  });
  ui.volume.addEventListener('pointerup', () => setTimeout(() => {
    volumeHold = null;
    paintVolume();
  }, 0));
  ui.volume.addEventListener('pointercancel', () => {
    if (volumeHold === null) return;
    const before = volumeHold.before;
    if (ui.volume.value !== before) {
      ui.volume.value = before;
      changeVolume();
    }
    volumeHold = null;
    paintVolume();
  });
  ui.volume.addEventListener('input', changeVolume);
  ui.volume.addEventListener('change', changeVolume);

  ui.play.addEventListener('click', togglePlay);
  ui.previous.addEventListener('click', () => send({ type: 'previous' }, true));
  ui.next.addEventListener('click', () => send({ type: 'next' }, true));
  ui.queue.addEventListener('click', (event) => {
    const button = event.target.closest('button');
    if (!button || !send({ type: 'jump', id: button.dataset.id }, true)) return;
    clearGoing();
    button.classList.add('going');
  });
  ui.retry.addEventListener('click', () => {
    if (outdated && readStore()) location.reload();
    else restart();
  });
  for (const image of [ui.cover, ui['mini-cover'], ui['list-cover']]) {
    image.addEventListener('load', () => { image.hidden = false; });
    image.addEventListener('error', () => { image.hidden = true; });
  }
  ui['tab-now'].addEventListener('click', goNow);
  ui['tab-library'].addEventListener('click', goLibrary);
  for (const tab of [ui['tab-now'], ui['tab-library']]) {
    tab.addEventListener('keydown', (event) => {
      if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return;
      event.preventDefault();
      const other = tab === ui['tab-now'] ? ui['tab-library'] : ui['tab-now'];
      other.focus();
      other.click();
    });
  }
  ui['mini-open'].addEventListener('click', goNow);
  ui['mini-play'].addEventListener('click', togglePlay);
  ui.back.addEventListener('click', () => history.back());
  ui.lists.addEventListener('click', (event) => {
    const button = event.target.closest('button');
    if (button) openList(button.dataset.id);
  });
  ui.songs.addEventListener('click', (event) => {
    const button = event.target.closest('button');
    if (!button || !list) return;
    const index = Number(button.dataset.index);
    const item = list.items[index];
    if (!item || !item.playable) return;
    const tap = { index, item };
    list.tap = tap;
    clearGoing();
    button.classList.add('going');
    followTap();
    setTimeout(() => { if (list && list.tap === tap) dropTap(); }, TAP_PATIENCE);
  });
  for (const [id, shuffle] of [['play-all', false], ['shuffle', true]]) {
    ui[id].addEventListener('click', () => {
      if (list) send({ type: 'play_list', id: list.id, shuffle }, true);
    });
  }
  ui['library-retry'].addEventListener('click', () => {
    if (!send({ type: 'library' }, true)) return;
    library = null;
    render();
    ui['library-title'].focus({ preventScroll: true });
  });
  ui['list-retry'].addEventListener('click', () => {
    if (!list) return;
    list.failed = false;
    ask(0);
    render();
  });
  const settle = () => {
    if (frame || view !== 'list') return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      if (view === 'list') renderList(conn === 'ready' && got);
    });
  };
  window.addEventListener('scroll', settle, { passive: true });
  window.addEventListener('resize', () => {
    sizeWash();
    settle();
  });
  window.addEventListener('popstate', (event) => show(event.state));
  document.addEventListener('touchstart', () => {}, { passive: true });

  window.addEventListener('hashchange', () => {
    if (takeToken()) restart();
  });
  window.addEventListener('storage', (event) => {
    if (event.key !== STORE || !event.newValue || event.newValue === token) return;
    token = event.newValue;
    restart();
  });

  document.addEventListener('visibilitychange', () => {
    if (document.hidden) {
      hiddenAt = now();
      clearTimeout(retryTimer);
      clearTimeout(ackTimer);
      ackTimer = undefined;
      releaseSliders();
    } else if (!ready || now() - hiddenAt > 3000) {
      refresh();
    } else {
      lastHeard = 0;
      paintTime(false);
    }
  });
  window.addEventListener('online', refresh);
  window.addEventListener('offline', () => {
    if (conn !== 'unpaired' && !outdated) closed(1006);
  });
  window.addEventListener('pagehide', drop);
  window.addEventListener('pageshow', (event) => {
    if (event.persisted) refresh();
  });

  setInterval(() => {
    if (document.hidden || !got) return;
    paintTime(false);
    if (ready && duration && isPlaying() && !loading && !overran && basePosition + (now() - baseAt) * rate > duration + 8000) {
      overran = true;
      refresh();
    }
  }, 250);
  setInterval(() => {
    if (!document.hidden && ready && ackTimer === undefined && now() - lastHeard >= 10000) ping();
  }, 1000);

  if ('scrollRestoration' in history) history.scrollRestoration = 'manual';
  if (!takeToken()) token = readStore();
  if (!token) conn = 'unpaired';
  if (!history.state) history.replaceState({ v: 'now', d: 0 }, '');
  recallWords();
  sizeWash();
  show(history.state);
  connect();
})();
