function initializeAddress(container) {
    const fields = [...container.querySelectorAll("select")];
    const status = container.querySelector("[data-address-status]");
    const retry = container.querySelector("[data-address-retry]");
    const routes = ["provinces", "cities", "barangays"];
    let pending;

    // Disabled fields are omitted from submissions, including on Enter.
    container.closest("form")?.addEventListener("submit", event => {
        if (pending || !retry.hidden) {
            event.preventDefault();
            if (pending) status.textContent = "Loading address options…";
            else retry.focus();
        }
    });

    async function load(start, restore = false) {
        pending?.abort();
        const request = new AbortController();
        pending = request;
        status.textContent = "";
        retry.hidden = true;
        container.setAttribute("aria-busy", "true");

        for (const child of fields.slice(start + 1)) {
            child.disabled = true;
            child.replaceChildren();
        }

        let i = start;
        try {
            for (; i < routes.length; i++) {
                const parent = fields[i];
                const child = fields[i + 1];
                if (!parent.value) break;

                const url = `${container.dataset.prefix}/${routes[i]}/${encodeURIComponent(parent.value)}`;
                const response = await fetch(url, {
                    headers: { Accept: "application/json" },
                    signal: request.signal,
                });
                if (!response.ok) throw new Error(response.statusText);
                const rows = await response.json();
                if (request.signal.aborted) return;

                const key = child.name === "barangay_id" ? "code" : child.name;
                const options = rows.map(row => new Option(row.name, row[key]));
                child.replaceChildren(...options);
                child.disabled = options.length === 0;
                if (restore && options.some(option => option.value === child.dataset.selected)) {
                    child.value = child.dataset.selected;
                }
            }
        } catch {
            if (request.signal.aborted) return;
            status.textContent = "Could not load address options.";
            retry.hidden = false;
            retry.onclick = () => load(i, restore);
        } finally {
            if (!request.signal.aborted) {
                pending = undefined;
                container.setAttribute("aria-busy", "false");
                if (retry.hidden) status.textContent = "";
            }
        }
    }

    fields.slice(0, -1).forEach((field, index) => {
        field.addEventListener("change", () => load(index));
    });
    load(0, true);
}

document.querySelectorAll("[data-address-fields]").forEach(initializeAddress);
