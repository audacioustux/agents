// OmniRoute decodes compressed requests: turn on omp's own request compression for it.
// models.yml has no setting for this (can1357/oh-my-pi#16089).
import type { ExtensionAPI } from "@oh-my-pi/pi-coding-agent";

export default function omnirouteCompression(pi: ExtensionAPI) {
	pi.registerProvider("omniroute", {
		rules: { "request-encodings": ["zstd", "gzip"], "endpoint-hosts": ["omni.tux.bd"] },
	});
}
