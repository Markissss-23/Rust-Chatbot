"use strict";

const ui = Object.fromEntries([
    "sidebar", "menu", "backdrop", "history", "connection", "new-chat", "delete-chat",
    "delete-dialog", "chat-title", "chat-scroll", "welcome", "messages", "error",
    "composer", "message", "send"
].map(id => [id, document.getElementById(id)]));

const maxMessageLength = 8000;
const dateFormat = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });
let conversations = [];
let current = null;
let busy = false;

async function request(path, { method = "GET", body } = {}) {
    const options = { method };
    if (body) {
        options.headers = { "Content-Type": "application/json" };
        options.body = JSON.stringify(body);
    }
    const response = await fetch(path, options);
    if (response.status === 204) return;
    const data = await response.json().catch(() => null);
    if (!response.ok) throw new Error(data?.error || `Request failed (HTTP ${response.status}).`);
    if (data === null) throw new Error("The server returned an unexpected response.");
    return data;
}

function conversationPath(id) {
    return `/api/conversations/${encodeURIComponent(id)}`;
}

function showError(message = "") {
    ui.error.textContent = message;
    ui.error.hidden = !message;
}

function setConnection(state, label) {
    ui.connection.dataset.state = state;
    ui.connection.lastChild.textContent = ` ${label}`;
}

function renderHistory() {
    if (!conversations.length) {
        const empty = document.createElement("div");
        empty.className = "history-empty";
        empty.textContent = "No conversations yet";
        ui.history.replaceChildren(empty);
        return;
    }

    ui.history.replaceChildren(...conversations.map(chat => {
        const button = document.createElement("button");
        button.type = "button";
        button.textContent = chat.title;
        button.title = chat.title;
        button.disabled = busy;
        button.setAttribute("aria-current", String(chat.id === current?.id));
        button.addEventListener("click", () => openChat(chat.id));
        return button;
    }));
}

async function refreshHistory() {
    try {
        conversations = await request("/api/conversations");
        setConnection("online", "Server online");
        renderHistory();
    } catch (error) {
        setConnection("offline", "History unavailable");
        if (ui.error.hidden) showError(error.message);
    }
}

function syncComposer() {
    const value = ui.message.value.trim();
    const tooLong = [...value].length > maxMessageLength;
    ui.message.setCustomValidity(tooLong ? `Use ${maxMessageLength} characters or fewer.` : "");
    ui.message.style.height = "auto";
    ui.message.style.height = `${ui.message.scrollHeight}px`;
    ui.send.disabled = busy || !value || tooLong;
}

function setBusy(value) {
    busy = value;
    ui.message.readOnly = busy;
    ui["new-chat"].disabled = busy;
    ui["delete-chat"].disabled = busy;
    ui.history.querySelectorAll("button").forEach(button => { button.disabled = busy; });
    ui.welcome.querySelectorAll("button").forEach(button => { button.disabled = busy; });
    syncComposer();
}

function toggleSidebar(open) {
    ui.sidebar.classList.toggle("open", open);
    ui.backdrop.hidden = !open;
    ui.menu.setAttribute("aria-expanded", String(open));
}

function appendMessage({ role, content, created_at }, pending = false) {
    const user = role === "user";
    const row = document.createElement("article");
    row.className = `message ${user ? "user" : "assistant"}${pending ? " pending" : ""}`;
    if (created_at) {
        const timestamp = new Date(created_at);
        if (!Number.isNaN(timestamp.valueOf())) row.title = dateFormat.format(timestamp);
    }

    if (!user) {
        const icon = document.createElement("span");
        icon.className = "message-icon";
        icon.setAttribute("aria-hidden", "true");
        const avatar = document.createElement("span");
        avatar.className = "pixel-avatar";
        icon.append(avatar);
        row.append(icon);
    }

    const body = document.createElement("div");
    body.className = "message-body";
    const label = document.createElement("div");
    label.className = "message-label";
    label.textContent = user ? "You" : "Yuki";
    const text = document.createElement("p");
    text.className = "message-text";
    text.textContent = content;
    body.append(label, text);
    row.append(body);
    ui.messages.append(row);
    return row;
}

function scrollToLatest() {
    ui["chat-scroll"].scrollTop = ui["chat-scroll"].scrollHeight;
}

function renderChat() {
    ui["chat-title"].textContent = current?.title || "New chat";
    ui["delete-chat"].hidden = !current;
    ui.messages.replaceChildren();
    const messages = current?.messages || [];
    ui.welcome.hidden = messages.length > 0;
    ui.messages.hidden = messages.length === 0;
    messages.forEach(message => appendMessage(message));
    renderHistory();
    scrollToLatest();
}

function startNewChat() {
    current = null;
    ui.message.value = "";
    syncComposer();
    showError();
    renderChat();
    toggleSidebar(false);
    ui.message.focus();
}

async function openChat(id) {
    if (busy || current?.id === id) {
        toggleSidebar(false);
        return;
    }
    setBusy(true);
    showError();
    toggleSidebar(false);
    try {
        current = await request(conversationPath(id));
        ui.message.value = "";
        renderChat();
    } catch (error) {
        showError(error.message);
    } finally {
        setBusy(false);
    }
}

async function sendMessage(event) {
    event.preventDefault();
    const content = ui.message.value.trim();
    if (busy || !content || !ui.message.reportValidity()) return;
    showError();
    setBusy(true);
    ui.message.value = "";
    syncComposer();

    let sent = false;
    try {
        current ??= await request("/api/conversations", { method: "POST" });
        ui["delete-chat"].hidden = false;
        ui.welcome.hidden = true;
        ui.messages.hidden = false;
        appendMessage({ role: "user", content });
        const pending = appendMessage({ role: "assistant", content: "Waiting for a reply…" }, true);
        scrollToLatest();

        const { reply } = await request(`${conversationPath(current.id)}/messages`, {
            method: "POST",
            body: { content }
        });
        sent = true;
        current.messages.push({ role: "user", content }, reply);
        pending.remove();
        appendMessage(reply);
        scrollToLatest();
    } catch (error) {
        renderChat();
        ui.message.value = content;
        showError(error.message);
    } finally {
        await refreshHistory();
        const summary = conversations.find(chat => chat.id === current?.id);
        if (summary && sent) {
            current.title = summary.title;
            ui["chat-title"].textContent = summary.title;
        }
        setBusy(false);
        ui.message.focus();
    }
}

ui["new-chat"].addEventListener("click", startNewChat);
ui.menu.addEventListener("click", () => toggleSidebar(!ui.sidebar.classList.contains("open")));
ui.backdrop.addEventListener("click", () => toggleSidebar(false));
document.addEventListener("keydown", event => {
    if (event.key === "Escape" && ui.sidebar.classList.contains("open")) {
        toggleSidebar(false);
        ui.menu.focus();
    }
});
ui.welcome.querySelectorAll("[data-prompt]").forEach(button => {
    button.addEventListener("click", () => {
        ui.message.value = button.dataset.prompt;
        syncComposer();
        ui.message.focus();
    });
});
ui.message.addEventListener("input", syncComposer);
ui.message.addEventListener("keydown", event => {
    if (event.key !== "Enter" || event.shiftKey || event.isComposing) return;
    event.preventDefault();
    ui.composer.requestSubmit();
});
ui.composer.addEventListener("submit", sendMessage);
ui["delete-chat"].addEventListener("click", () => {
    ui["delete-dialog"].returnValue = "";
    ui["delete-dialog"].showModal();
});
ui["delete-dialog"].addEventListener("close", async () => {
    if (ui["delete-dialog"].returnValue !== "delete" || !current) return;
    showError();
    setBusy(true);
    try {
        await request(conversationPath(current.id), { method: "DELETE" });
        conversations = conversations.filter(chat => chat.id !== current.id);
        startNewChat();
        await refreshHistory();
    } catch (error) {
        showError(error.message);
    } finally {
        setBusy(false);
    }
});

refreshHistory();
