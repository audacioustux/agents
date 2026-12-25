// omp compresses request bodies only for its built-in providers (can1357/oh-my-pi#16089).
// Our gateway decodes zstd as well, and every turn resends the whole conversation, so do the
// same for it. Delete this file once omp has a setting for custom providers.
const GATEWAY = "https://omni.tux.bd/";
const MIN_BYTES = 1024;
const INSTALLED = Symbol.for("tux.bd/compress-gateway");

export default function compressGateway() {
	// omp runs this again for each subagent in the same process: wrap once.
	const send = globalThis.fetch as typeof fetch & { [INSTALLED]?: true };
	if (send[INSTALLED]) return;

	let refused = false; // the gateway took a request plain that it had refused compressed
	const wrapped = async (input: string | URL | Request, init?: RequestInit) => {
		const body = init?.body;
		if (refused || typeof body !== "string" || body.length < MIN_BYTES) return send(input, init);
		if (input instanceof Request || !String(input).startsWith(GATEWAY)) return send(input, init);
		const headers = new Headers(init?.headers);
		if (headers.has("content-encoding")) return send(input, init);

		headers.set("content-encoding", "zstd");
		headers.delete("content-length");
		const packed = (await Bun.zstdCompress(body, { level: 3 })) as BodyInit;
		const response = await send(input, { ...init, headers, body: packed });
		if (response.status !== 400 && response.status !== 415) return response;

		const plain = await send(input, init);
		refused = plain.ok;
		return plain;
	};
	globalThis.fetch = Object.assign(wrapped, send, { [INSTALLED]: true as const }) as typeof fetch;
}
