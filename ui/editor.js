'use strict';

const tabs = [
  ['Items', 'dat001.eif'], ["NPC's", 'dtn001.enf'],
  ['Spells', 'dsl001.esf'], ['Classes', 'dat001.ecf'],
];
const $ = id => document.getElementById(id);
const batchSize = 48;
const state = {
  tab: 0, selected: [], queries: [], records: null, fields: [],
  options: {}, gfx: { generation: 0, resources: {}, files: 0, errors: [] },
  picker: null, dirty: false, gender: 1,
};

const pending = new Map();
let nextRequest = 1;

/**
 * Associates each Rust reply with its pending request. The request ID is
 * independent of any PUB record ID carried by the action.
 */
function rpc(action, args = {}) {
  return new Promise((resolve, reject) => {
    const id = nextRequest++;
    pending.set(id, { resolve, reject });
    window.ipc.postMessage(JSON.stringify({ request_id: id, action, ...args }));
  });
}
window.receiveEditorResponse = (id, { result, error }) => {
  const request = pending.get(id);
  pending.delete(id);
  if (error) request?.reject(new Error(error));
  else request?.resolve(result);
};

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

function button(label, onClick, className) {
  const node = el('button', className, label);
  node.type = 'button';
  node.addEventListener('click', onClick);
  return node;
}

function status(message, error = false) {
  $('status').textContent = message;
  $('status').classList.toggle('error', error);
  $('dirty').hidden = !state.dirty;
}

function failure(error) {
  status(error.message, true);
}

function confirmAction(title, text, label) {
  const dialog = $('confirm-dialog');
  if (dialog.open) return Promise.resolve(false);
  $('confirm-title').textContent = title;
  $('confirm-text').textContent = text;
  $('confirm-button').textContent = label;
  dialog.returnValue = 'cancel';
  dialog.showModal();
  return new Promise(resolve => {
    dialog.addEventListener('close', () => resolve(dialog.returnValue === 'confirm'), { once: true });
  });
}

window.requestEditorClose = async () => {
  document.activeElement?.blur();
  const { dirty } = await rpc('dirty');
  if (!dirty || await confirmAction('Discard edits?', 'You have changes in memory that have not been exported.', 'Discard and close')) window.ipc.postMessage('close');
};

function fieldIndex(tab, key) {
  return state.fields[tab].findIndex(field => field.key === key);
}

function value(tab, record, key) {
  return record.values[fieldIndex(tab, key)] ?? 0;
}

function getRecord(tab, id) {
  return state.records?.[tab]?.[id - 1];
}

function assign(tab, response) {
  state.records[tab][response.record.id - 1] = response.record;
  state.dirty = response.dirty;
  status('Edits are held in memory until export.');
}

function graphicUrl(file, id) {
  return id && state.gfx.files ? `/gfx/${state.gfx.generation}/${file}/${id}` : '';
}

function sprite(url, lazy = true) {
  const box = el('div', 'sprite-box');
  if (url) {
    const image = el('img');
    image.alt = '';
    if (lazy) image.loading = 'lazy';
    image.addEventListener('error', () => {
      image.hidden = true;
      box.classList.add('missing');
    });
    image.src = url;
    box.append(image);
  } else {
    box.classList.add('missing');
  }
  return box;
}

function cardGraphic(tab, record) {
  if (tab === 0) {
    const id = value(tab, record, 'graphic');
    return graphicUrl(23, id > 0 ? 100 + id * 2 : 0);
  }
  if (tab === 1) {
    const id = value(tab, record, 'graphic');
    return graphicUrl(21, id > 0 ? 101 + (id - 1) * 40 : 0);
  }
  if (tab === 2) {
    const id = value(tab, record, 'icon');
    return graphicUrl(25, id > 0 ? 100 + id : 0);
  }
  return '';
}

const statGroups = [[0, 'Default'], [1, 'Peasant'], [2, 'Priest'], [3, 'Magician'], [4, 'Rogue'], [5, 'Archer'], [6, 'Warrior']];
const genders = [[0, 'Female'], [1, 'Male']];

function optionsFor(tab, record, field) {
  if (tab === 0 && field.key === 'spec2' && value(tab, record, 'type') === 12) return genders;
  if (tab === 3 && field.key === 'type') return statGroups;
  if ((tab === 0 && field.key === 'class_req') || (tab === 3 && field.key === 'parent')) {
    return [[0, 'None'], ...(state.records?.[3] ?? []).filter(entry => !entry.empty && entry.id < 253 ** field.width).map(entry => [entry.id, `#${entry.id} · ${entry.name || 'Unnamed'}`])];
  }
  return field.options;
}

function fieldValueLabel(tab, record, key) {
  const field = state.fields[tab][fieldIndex(tab, key)];
  const number = value(tab, record, key);
  return optionsFor(tab, record, field).find(([id]) => id === number)?.[1] ?? String(number);
}

function metadata(tab, record) {
  if (record.empty) return 'Empty slot';
  const type = fieldValueLabel(tab, record, 'type');
  if (tab === 0 && value(tab, record, 'subtype')) return `${type} · ${fieldValueLabel(tab, record, 'subtype')}`;
  if (tab === 2) return `${type} · ${fieldValueLabel(tab, record, 'target')}`;
  if (tab === 3) {
    const parent = getRecord(tab, value(tab, record, 'parent'));
    return parent?.name ? `${type} · Parent #${parent.id}` : `Stat group · ${type}`;
  }
  return type;
}

function card(tab, record) {
  const name = record.name || (record.empty ? 'Empty slot' : 'Unnamed entry');
  const card = button('', () => {
    state.selected[tab] = record.id;
    state.gender = 1;
    if (tab === 0 && value(tab, record, 'type') === 12) state.gender = Number(value(tab, record, 'spec2') === 1);
    $('grid').querySelector('[aria-pressed=true]')?.setAttribute('aria-pressed', 'false');
    card.setAttribute('aria-pressed', 'true');
    renderInspector();
  }, 'card');
  card.dataset.id = record.id;
  card.setAttribute('aria-pressed', String(state.selected[tab] === record.id));
  if (tab !== 3) card.append(sprite(cardGraphic(tab, record)));
  const line = el('div', 'card-line');
  line.append(el('span', 'entry-id', `#${record.id}`));
  if (!record.empty && tab === 0) {
    const badge = el('span', 'badge', fieldValueLabel(tab, record, 'rarity'));
    badge.dataset.value = value(tab, record, 'rarity');
    line.append(badge);
  }
  if (tab === 1 && value(tab, record, 'boss')) line.append(el('span', 'badge boss', 'Boss'));
  const title = el('span', 'name', name);
  title.title = name;
  const detail = el('span', 'entry-meta', metadata(tab, record));
  detail.title = detail.textContent;
  card.append(line, title, detail);
  return card;
}

/**
 * Appends cards near the bottom of the viewport while keeping existing cards
 * mounted. The caller supplies the complete set of matches before batching.
 */
function incrementalGrid(scrollId, gridId) {
  const scroll = $(scrollId);
  const grid = $(gridId);
  let entries = [];
  let render;
  let count = 0;

  function appendBatch() {
    const end = Math.min(count + batchSize, entries.length);
    const cards = entries.slice(count, end).map(render);
    grid.append(...cards);
    count = end;
  }

  function fill() {
    while (count < entries.length && scroll.clientHeight
        && scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight <= 320) {
      appendBatch();
    }
  }

  scroll.addEventListener('scroll', fill, { passive: true });
  new ResizeObserver(fill).observe(scroll);

  return {
    get count() { return count; },
    reset(next, createCard, minimum = batchSize, scrollTop = 0) {
      entries = next;
      render = createCard;
      count = 0;
      grid.replaceChildren();
      while (count < Math.min(minimum, entries.length)) appendBatch();
      scroll.scrollTop = scrollTop;
      fill();
    },
  };
}

const libraryGrid = incrementalGrid('entry-scroll', 'grid');
const resourceGrid = incrementalGrid('picker-scroll', 'picker-grid');

function filteredRecords(tab) {
  const query = (state.queries[tab] || '').trim().toLowerCase();
  return (state.records?.[tab] ?? []).filter(record => {
    if (record.empty && !$('show-empty').checked) return false;
    return !query || record.name.toLowerCase().includes(query)
      || (query.startsWith('#') ? String(record.id) === query.slice(1) : String(record.id).includes(query));
  });
}

function renderLibrary(resetScroll = false) {
  const tab = state.tab;
  $('library-title').textContent = tabs[tab][0];
  $('filename').textContent = tabs[tab][1];
  const enabled = Boolean(state.records);
  for (const id of ['export', 'add', 'search', 'show-empty']) $(id).disabled = !enabled;
  $('search').value = state.queries[tab] || '';
  const grid = $('grid');
  $('record-count').textContent = '';
  if (!enabled) {
    libraryGrid.reset([], record => card(tab, record));
    const message = el('div', 'placeholder');
    message.append(el('p', '', 'Choose your PUB and GFX directories to get started.'), button('Open settings', showSettings, 'primary'));
    grid.append(message);
    return;
  }

  const records = filteredRecords(tab);
  const minimum = resetScroll ? batchSize : Math.max(batchSize, libraryGrid.count);
  const scrollTop = resetScroll ? 0 : $('entry-scroll').scrollTop;
  libraryGrid.reset(records, record => card(tab, record), minimum, scrollTop);
  if (!records.length) grid.append(el('div', 'placeholder', 'No matching entries.'));
  $('record-count').textContent = `${records.length} ${records.length === 1 ? 'entry' : 'entries'}`;
}

function updateCard(tab, record) {
  if (tab !== state.tab) return;
  const current = $('grid').querySelector(`[data-id="${record.id}"]`);
  if (current && filteredRecords(tab).some(entry => entry.id === record.id)) current.replaceWith(card(tab, record));
  else renderLibrary();
}

let animation;

/**
 * Plays the available frames at a consistent scale and uses the standing
 * image if no walking frames load. Replacing the preview cancels its animation.
 */
function animate(box, urls, mode, fallback) {
  const canvas = el('canvas');
  canvas.width = canvas.height = 100;
  const context = canvas.getContext('2d');
  context.imageSmoothingEnabled = false;
  box.append(canvas);
  let stopped = false;
  let interval;
  const frames = urls.map(url => {
    if (!url) return Promise.resolve(null);
    return new Promise(resolve => {
      const image = new Image();
      image.onload = () => resolve(image);
      image.onerror = () => resolve(null);
      image.src = url;
    });
  });
  Promise.all(frames).then(async images => {
    if (!images.some(Boolean) && fallback) {
      const standing = new Image();
      await new Promise(resolve => {
        standing.onload = () => { images[0] = standing; resolve(); };
        standing.onerror = resolve;
        standing.src = fallback;
      });
    }
    if (stopped) return;
    const available = images.filter(Boolean);
    if (!available.length) {
      canvas.hidden = true;
      box.classList.add('missing');
      return;
    }
    let frame = 0;
    const maxWidth = Math.max(...available.map(image => image.width));
    const maxHeight = Math.max(...available.map(image => image.height));
    const draw = () => {
      const image = available[frame++ % available.length];
      const scale = mode === 'npc' ? Math.min(2, 96 / maxWidth, 93 / maxHeight) : 1;
      const width = image.width * scale;
      const height = image.height * scale;
      const y = mode === 'npc' ? 94 - height : (100 - height) / 2;
      context.clearRect(0, 0, 100, 100);
      context.drawImage(image, (100 - width) / 2, y, width, height);
    };
    draw();
    if (available.length > 1) interval = setInterval(draw, 135);
  });
  animation = () => {
    stopped = true;
    clearInterval(interval);
  };
}

function preview(label, content, onClick) {
  const node = onClick ? button('', onClick, 'preview') : el('div', 'preview static');
  node.append(content, el('span', '', label));
  return node;
}

function wearable(record) {
  return [10, 11, 12, 13, 14].includes(value(0, record, 'type'));
}

function renderPreviews(tab, record) {
  const group = el('div', 'preview-group');
  const area = el('div');
  area.append(group);
  if (tab === 0) {
    const graphic = value(tab, record, 'graphic');
    group.append(preview('Paperdoll', sprite(cardGraphic(tab, record), false), () => openPicker('item', tab, record)));
    if (wearable(record)) {
      const type = value(tab, record, 'type');
      const subtype = value(tab, record, 'subtype');
      const gender = type === 12 ? Number(value(tab, record, 'spec2') === 1) : state.gender;
      const box = el('div', 'sprite-box');
      const equipped = value(tab, record, 'spec1');
      const offhand = type === 10 && subtype === 4 ? value(tab, record, 'spec3') : 0;
      animate(box, [0, 1, 2, 3].map(frame => state.gfx.files ? `/walk/${state.gfx.generation}/${type}/${gender}/${equipped}/${offhand}/${frame}` : ''), 'player');
      group.append(preview('Walking sprite', box, () => openPicker('wearable', tab, record, gender)));
      if (type !== 12) {
        const genderButtons = el('div', 'walk-controls');
        for (const [id, title] of genders) {
          const toggle = button(title, () => {
            state.gender = id;
            renderInspector(false);
          });
          toggle.setAttribute('aria-pressed', String(gender === id));
          genderButtons.append(toggle);
        }
        area.append(genderButtons);
      }
    }
    group.append(preview('Ground drop', sprite(graphicUrl(23, record.id === 1 ? 369 : graphic ? 99 + graphic * 2 : 0), false)));
  } else if (tab === 1) {
    const id = value(tab, record, 'graphic');
    const box = el('div', 'sprite-box');
    animate(box, [105, 106, 107, 108].map(frame => graphicUrl(21, id ? frame + (id - 1) * 40 : 0)), 'npc', cardGraphic(tab, record));
    group.append(preview('Walking sprite', box, () => openPicker('npc', tab, record)));
  } else if (tab === 2) {
    group.append(preview('Spell icon', sprite(cardGraphic(tab, record), false), () => openPicker('spell', tab, record)));
  }
  return area;
}

function labelFor(tab, record, field) {
  if (tab !== 0) return field.label;
  const type = value(tab, record, 'type');
  if (field.key === 'spec1') {
    if (wearable(record)) return 'Equipment graphic ID';
    return { 4: 'Destination map', 5: 'Skin ID', 6: 'EXP reward', 9: 'Key ID', 23: 'Effect ID', 24: 'Hair color' }[type] ?? field.label;
  }
  if (field.key === 'spec2') return { 4: 'Destination X', 12: 'Gender' }[type] ?? field.label;
  if (field.key === 'spec3') return { 4: 'Destination Y', 10: 'Offhand graphic ID' }[type] ?? field.label;
  return field.label;
}

function selectedHeading(tab, record) {
  const heading = $('inspector-heading');
  heading.replaceChildren();
  const line = el('div', 'inspector-title');
  line.append(el('span', 'entry-id', `#${record.id}`), el('h2', '', record.name || (record.empty ? 'Empty slot' : 'Unnamed entry')));
  heading.append(line);
  const actions = el('div', 'entry-actions');
  actions.append(button('Duplicate', () => addEntry(record.id)), button('Delete', async () => {
    if (await confirmAction('Delete entry?', `Entry #${record.id} will become an empty slot. Existing IDs will stay in place.`, 'Delete entry')) {
      try {
        assign(tab, await rpc('delete', { tab, id: record.id }));
        state.selected[tab] = undefined;
        renderLibrary();
        renderInspector();
      } catch (error) { failure(error); }
    }
  }, 'danger'));
  if (!record.empty) heading.append(actions);
}

function inputField(label, input, wide = false) {
  const field = el('label', wide ? 'field wide' : 'field');
  field.append(el('span', '', label), input);
  return field;
}

function textField(tab, record, key) {
  const input = el('input');
  input.type = 'text';
  input.maxLength = 252;
  input.value = record[key];
  input.addEventListener('change', async () => {
    try {
      const response = await rpc('set_text', { tab, id: record.id, chant: key === 'chant', value: input.value });
      assign(tab, response);
      input.removeAttribute('aria-invalid');
      updateCard(tab, response.record);
      if (state.tab === tab && state.selected[tab] === record.id) selectedHeading(tab, response.record);
    } catch (error) {
      input.setAttribute('aria-invalid', 'true');
      failure(error);
    }
  });
  input.addEventListener('keydown', event => {
    if (event.key === 'Enter') input.blur();
  });
  return inputField(key === 'name' ? 'Name' : 'Chant', input, true);
}

async function writeNumber(tab, id, index, number) {
  const response = await rpc('set_number', { tab, id, index, value: number });
  assign(tab, response);
  updateCard(tab, response.record);
  return response.record;
}

function numericField(tab, record, field, index) {
  const options = optionsFor(tab, record, field);
  const current = record.values[index];
  const max = 253 ** field.width - 1;
  const input = el(options.length ? 'select' : 'input');
  if (options.length) {
    const entries = options.some(([id]) => id === current) ? options : [...options, [current, `Other (${current})`]];
    for (const [id, label] of entries) {
      const option = el('option', '', label);
      option.value = id;
      input.append(option);
    }
  } else {
    input.type = 'number';
    input.min = 0;
    input.max = max;
    input.step = 1;
    input.addEventListener('keydown', event => { if (event.key === 'Enter') input.blur(); });
  }
  input.value = current;
  input.addEventListener('change', async () => {
    try {
      const number = Number(input.value);
      if (!input.value || !Number.isInteger(number) || number < 0 || number > max) throw new Error(`Enter a whole number between 0 and ${max}.`);
      await writeNumber(tab, record.id, index, number);
      input.removeAttribute('aria-invalid');
      if (['graphic', 'icon', 'type', 'subtype', 'spec1', 'spec2', 'spec3'].includes(field.key)
          && state.tab === tab && state.selected[tab] === record.id) {
        refreshInspector(tab, record.id, field.key === 'type');
      }
    } catch (error) {
      input.setAttribute('aria-invalid', 'true');
      failure(error);
    }
  });
  return inputField(labelFor(tab, record, field), input);
}

function refreshInspector(tab, id, rebuildFields) {
  if (rebuildFields) {
    renderInspector(false);
  } else {
    const previous = $('inspector-body').querySelector('.entry-previews');
    if (previous) {
      animation?.();
      const updated = renderPreviews(tab, getRecord(tab, id));
      updated.className = 'entry-previews';
      previous.replaceWith(updated);
    }
  }
}

function renderInspector(resetScroll = true) {
  const body = $('inspector-body');
  const oldScroll = body.scrollTop;
  animation?.();
  animation = undefined;
  body.replaceChildren();
  const tab = state.tab;
  const record = getRecord(tab, state.selected[tab]);
  if (!record) {
    $('inspector-heading').replaceChildren(el('h2', '', 'Entry editor'));
    body.append(el('div', 'placeholder', 'Select an entry to edit it.'));
    return;
  }
  selectedHeading(tab, record);
  if (tab < 3) {
    const previews = renderPreviews(tab, record);
    previews.className = 'entry-previews';
    body.append(previews);
  }
  const groups = new Map();
  const identity = el('div', 'fields');
  identity.append(textField(tab, record, 'name'));
  if (tab === 2) identity.append(textField(tab, record, 'chant'));
  groups.set('Identity', identity);
  state.fields[tab].forEach((field, index) => {
    if (!groups.has(field.group)) groups.set(field.group, el('div', 'fields'));
    groups.get(field.group).append(numericField(tab, record, field, index));
  });
  for (const [name, fields] of groups) {
    const group = el('fieldset', 'form-group');
    group.append(el('legend', '', name), fields);
    body.append(group);
  }
  body.scrollTop = resetScroll ? 0 : oldScroll;
}

/**
 * Groups EGF resource IDs into PUB graphic IDs using the frame layout for
 * each graphics library. The first available matching frame represents the group.
 */
function resourceChoices(type, tab, record, gender) {
  const index = state.gfx.resources;
  let file, stride, frames, first, key, title;
  switch (type) {
    case 'item': [file, stride, frames, first, key, title] = [23, 2, [0], 102, 'graphic', 'Choose a paperdoll graphic']; break;
    case 'npc': [file, stride, frames, first, key, title] = [21, 40, [0, 1, 2, 3, 4, 5, 6, 7], 101, 'graphic', 'Choose an NPC graphic']; break;
    case 'spell': [file, stride, frames, first, key, title] = [25, 1, [0], 101, 'icon', 'Choose a spell icon']; break;
    case 'wearable': {
      const item = value(tab, record, 'type');
      [file, stride, frames] = {
        10: [17, 100, [0, 1, 2, 3, 4, 5]],
        11: [19, 50, [0, 1, 2, 3, 4, 5]],
        12: [13, 50, [0, 1, 2, 3, 4, 5]],
        13: [15, 10, [0, 2]],
        14: [11, 40, [0, 1, 2, 3, 4, 5]],
      }[item];
      file += 1 - gender;
      [first, key, title] = [101, 'spec1', 'Choose an equipment graphic'];
      break;
    }
  }
  const ids = new Map();
  for (const resource of index[file] ?? []) {
    const offset = resource - first;
    if (offset < 0 || !frames.includes(offset % stride)) continue;
    const id = Math.floor(offset / stride) + 1;
    if (!ids.has(id)) ids.set(id, resource);
  }
  return { file, key, title, ids };
}

function openPicker(type, tab, record, gender) {
  const choices = resourceChoices(type, tab, record, gender);
  state.picker = { ...choices, tab, record };
  $('picker-title').textContent = choices.title;
  $('picker-search').value = '';
  $('picker-dialog').showModal();
  renderPicker();
  $('picker-search').focus();
}

function renderPicker() {
  const picker = state.picker;
  const query = $('picker-search').value.trim().replace(/^#/, '');
  const ids = [...picker.ids].filter(([id]) => !query || String(id).includes(query));
  if (!query && state.gfx.files) ids.unshift([0, 0]);
  const grid = $('picker-grid');
  resourceGrid.reset(ids, ([id, resource]) => {
    const selected = value(picker.tab, getRecord(picker.tab, picker.record.id), picker.key);
    const node = button('', async () => {
      try {
        await writeNumber(picker.tab, picker.record.id, fieldIndex(picker.tab, picker.key), id);
        $('picker-dialog').close();
        renderInspector(false);
      } catch (error) { failure(error); }
    }, 'resource');
    node.setAttribute('aria-pressed', String(id === selected));
    node.append(sprite(graphicUrl(picker.file, resource)), el('span', 'entry-id', id ? `#${id}` : 'None'));
    return node;
  });
  if (!ids.length) grid.append(el('div', 'placeholder', state.gfx.files ? 'No matching graphics.' : 'Choose a GFX directory in Settings.'));
  $('picker-count').textContent = `${ids.length} ${ids.length === 1 ? 'choice' : 'choices'}`;
}

async function addEntry(duplicate = null) {
  const tab = state.tab;
  try {
    const response = await rpc('add', { tab, duplicate });
    assign(tab, response);
    state.selected[tab] = response.record.id;
    state.queries[tab] = '';
    if (filteredRecords(tab).length > Math.max(libraryGrid.count, batchSize)) {
      state.queries[tab] = `#${response.record.id}`;
    }
    if (state.tab === tab) {
      renderLibrary(true);
      renderInspector();
      $('grid').querySelector(`[data-id="${response.record.id}"]`)?.scrollIntoView({ block: 'nearest' });
    }
  } catch (error) { failure(error); }
}

function showSettings() {
  for (const key of ['gfx', 'pubs', 'export']) $(`${key}-path`).value = state.options[key] || '';
  $('settings-error').textContent = '';
  $('settings-dialog').showModal();
}

function reportPaths() {
  if (state.gfx.errors.length && !state.gfx.files) status(state.gfx.errors[0], true);
  else if (state.gfx.errors.length) status(`${state.gfx.files} GFX libraries loaded · ${state.gfx.errors.length} unavailable.`);
  else if (state.records) status(state.gfx.files ? `${state.gfx.files} GFX libraries loaded.` : 'Set a GFX directory to enable previews.');
  else status('Choose a PUB directory in Settings.');
  $('status').title = state.gfx.errors.join('\n');
}

async function exportPubs() {
  $('export').disabled = true;
  try {
    let result = await rpc('export', { destination: null, overwrite: false });
    if (result.confirm_overwrite) {
      const destination = result.confirm_overwrite;
      if (!await confirmAction('Replace PUB files?', `Existing PUB files in ${destination} will be overwritten.`, 'Replace files')) return;
      result = await rpc('export', { destination, overwrite: true });
    }
    if (result.exported) {
      state.dirty = result.dirty;
      status(`Exported 4 PUB files to ${result.exported}`);
    }
  } catch (error) {
    failure(error);
  } finally {
    $('export').disabled = !state.records;
  }
}

async function initialize() {
  try {
    const data = await rpc('init');
    state.fields = data.schema;
    state.options = data.settings;
    state.gfx = data.gfx;
    state.records = data.document.records;
    state.dirty = data.document.dirty;
    $('version').textContent = `version: ${data.version}`;
    reportPaths();
    if (data.startup_error) status(data.startup_error, true);
    renderLibrary();
    renderInspector();
  } catch (error) { failure(error); }
}

for (const [index, [title, file]] of tabs.entries()) {
  const tab = button(title, () => {
    state.tab = index;
    for (const node of $('tabs').children) node.setAttribute('aria-pressed', String(node === tab));
    renderLibrary(true);
    renderInspector();
  });
  tab.title = file;
  tab.setAttribute('aria-pressed', String(index === 0));
  $('tabs').append(tab);
}
for (const close of document.querySelectorAll('[data-close]')) close.addEventListener('click', () => close.closest('dialog').close());
$('settings').addEventListener('click', showSettings);
$('about').addEventListener('click', () => $('about-dialog').showModal());
$('website').addEventListener('click', () => rpc('website').catch(failure));
$('export').addEventListener('click', exportPubs);
$('add').addEventListener('click', () => addEntry());
$('search').addEventListener('input', () => {
  state.queries[state.tab] = $('search').value;
  renderLibrary(true);
});
$('show-empty').addEventListener('change', () => {
  renderLibrary(true);
});
$('picker-search').addEventListener('input', renderPicker);
for (const browse of document.querySelectorAll('[data-browse]')) {
  browse.addEventListener('click', async () => {
    const key = browse.dataset.browse;
    const input = $(`${key}-path`);
    const title = { gfx: 'Choose GFX directory', pubs: 'Choose PUB directory', export: 'Choose export directory' }[key];
    try {
      const { path } = await rpc('browse', { title, current: input.value });
      if (path) input.value = path;
    } catch (error) { $('settings-error').textContent = error.message; }
  });
}

$('settings-form').addEventListener('submit', async event => {
  event.preventDefault();
  const form = event.currentTarget;
  const submit = form.querySelector('[type=submit]');
  submit.disabled = true;
  const paths = Object.fromEntries(new FormData(form));
  try {
    let result = await rpc('settings', { paths, discard: false });
    if (result.confirm_discard) {
      if (!await confirmAction('Open a different PUB directory?', 'Your current edits will be discarded.', 'Discard and open')) return;
      result = await rpc('settings', { paths, discard: true });
    }
    state.options = result.settings;
    state.gfx = result.gfx;
    if (result.document) {
      state.records = result.document.records;
      state.dirty = result.document.dirty;
      state.selected = [];
      state.queries = [];
    }
    $('settings-dialog').close();
    reportPaths();
    renderLibrary(true);
    renderInspector();
  } catch (error) {
    $('settings-error').textContent = error.message;
  } finally {
    submit.disabled = false;
  }
});
initialize();
