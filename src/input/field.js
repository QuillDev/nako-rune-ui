// Rune positions and clips the host. Keep its child mounted through redraws so the
// browser retains the keyboard, selection handles, composition and undo history.
let nextForm = 0;
export function credentials() {
    const form = document.createElement('form');
    form.id = `credentials-${++nextForm}`;
    form.method = 'post';
    form.autocomplete = 'on';
    form.addEventListener('submit', event => {
        event.preventDefault();
        form.elements.namedItem('current-password')?.dispatchEvent(new Event('commit'));
    });
    document.body.append(form);
    return form;
}

export function editor(host, form, area, send) {
    const input = document.createElement(area ? 'textarea' : 'input');
    input.className = 'nako-editor';
    const style = document.createElement('style');
    style.textContent = `.nako-editor { margin:0; border:0; background:transparent; outline:none;
        appearance:none; resize:none; user-select:text; -webkit-user-select:text;
        touch-action:auto; -webkit-touch-callout:default; caret-color:currentColor; }
        .nako-editor::placeholder { color:var(--hint); opacity:1; }`;
    host.append(style, input);
    const events = new AbortController();
    const listen = (target, name, callback, capture = false) =>
        target.addEventListener(name, callback, {signal: events.signal, capture});
    let composing = false, secure = false, submit = false, keys = false, tab = false, files = false;
    let height = 0, pending = false, shiftEnter = false;
    const measure = () => {
        if (!area || !input.clientWidth) return;
        const top = input.scrollTop;
        input.style.height = '0px';
        const next = input.scrollHeight;
        input.style.height = '';
        input.scrollTop = top;
        if (next !== height) {
            height = next;
            send('resize', next);
        }
    };
    const observer = area ? new ResizeObserver(measure) : null;
    observer?.observe(host);
    const sync = () => {
        if (!composing && !input.disabled && !input.readOnly) { pending = true; send('edit'); }
    };
    listen(input, 'compositionstart', () => composing = true);
    listen(input, 'compositionend', () => { composing = false; sync(); });
    listen(input, 'input', () => { sync(); measure(); });
    listen(input, 'change', sync);
    listen(input, 'commit', () => { if (submit && !composing) send('submit'); });
    listen(input, 'focus', () => send('focus'));
    listen(input, 'blur', () => { composing = false; shiftEnter = false; send('blur'); });
    listen(input, 'selectionchange', () => {
        if (!composing && document.activeElement === input) send('selection');
    });
    for (const type of ['copy', 'cut', 'dragstart']) {
        listen(input, type, event => { if (secure) event.preventDefault(); });
    }
    listen(input, 'paste', event => {
        if (!files || input.readOnly || input.disabled || secure) return;
        const data = event.clipboardData;
        if (!data?.files.length) return;
        send('files', Array.from(data.files));
        if (!data.types.includes('text/plain')) event.preventDefault();
    });
    // Software keyboards can report Send through beforeinput without an Enter keydown.
    listen(input, 'beforeinput', event => {
        if (!submit || composing || event.isComposing || shiftEnter || !event.cancelable) return;
        if (event.inputType === 'insertParagraph' || event.inputType === 'insertLineBreak') {
            event.preventDefault();
            send('submit');
        }
    });
    listen(input, 'keyup', () => { shiftEnter = false; });
    listen(input, 'keydown', event => {
        shiftEnter = event.key === 'Enter' && event.shiftKey;
        if (event.isComposing || composing || event.keyCode === 229) return;
        const key = event.key;
        if (key === 'Enter' && !area && input.autocomplete === 'username') {
            const password = form.elements.namedItem('current-password');
            if (password) { event.preventDefault(); password.focus(); return; }
        }
        const commit = key === 'Enter' && !event.shiftKey && submit;
        if (!commit && !(keys && ['ArrowUp', 'ArrowDown', 'Escape', 'Tab', 'Backspace'].includes(key))) return;
        if (key === 'Backspace' && input.value !== '' &&
            (area || input.inputMode !== 'search' || input.selectionStart !== 0 || input.selectionEnd !== 0)) return;
        if (commit || (!area && key.startsWith('Arrow')) || (key === 'Tab' && tab && !event.shiftKey)) event.preventDefault();
        if (commit && event.repeat) return;
        send('key', event);
    });
    // A password manager may fill the sibling field without an input event.
    const flush = () => { if (input.form === form) sync(); };
    listen(form, 'submit', flush, true);
    listen(document, 'pointerdown', flush, true);
    listen(document, 'keydown', event => { if (event.key === 'Enter') flush(); }, true);
    return {
        input,
        acknowledge() { pending = false; },
        update(value, hint, label, mode, fill, secret, revealed, disabled, readonly, invalid,
               canSubmit, hasKeys, completeOnTab, acceptsFiles, css) {
            secure = secret;
            submit = canSubmit;
            keys = hasKeys;
            tab = completeOnTab;
            files = acceptsFiles;
            const type = secure && !revealed ? 'password' : 'text';
            if (!area && input.type !== type) input.type = type;
            if (input.disabled !== disabled) input.disabled = disabled;
            if (input.readOnly !== readonly) input.readOnly = readonly;
            if (input.placeholder !== hint) input.placeholder = hint;
            if (input.inputMode !== mode) input.inputMode = mode;
            if (input.autocomplete !== fill) input.autocomplete = fill;
            input.setAttribute('aria-label', label || hint);
            input.setAttribute('aria-invalid', invalid);
            const credential = ['username', 'current-password', 'new-password', 'email'].includes(fill);
            if (credential) {
                if (input.name !== fill) input.name = fill;
                if (input.getAttribute('form') !== form.id) input.setAttribute('form', form.id);
            } else {
                input.removeAttribute('name');
                input.removeAttribute('form');
            }
            const correct = !secure && !credential && mode === 'text';
            input.autocapitalize = correct ? 'sentences' : 'off';
            input.setAttribute('autocorrect', correct ? 'on' : 'off');
            input.spellcheck = correct;
            input.enterKeyHint = fill === 'username' ? 'next' : submit ? (area ? 'send' : 'go') : area ? 'enter' : 'done';
            if (input._css !== css) { input.style.cssText = css; input._css = css; }
            if (!pending && !composing && input.value !== value) {
                if (credential && !readonly && CSS.supports('selector(:autofill)') && input.matches(':autofill')) sync();
                else { input.value = value; measure(); }
            }
        },
        dispose() {
            events.abort();
            observer?.disconnect();
            input.value = '';
            input.remove();
            style.remove();
        },
    };
}
