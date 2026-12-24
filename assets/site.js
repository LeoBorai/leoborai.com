// Loader for the WASM front-end (the `web/` crate). It runs after the page has
// rendered and loaded, once the browser is idle. The site is fully readable
// without it.
(() => {
	const meta = (name) => document.querySelector(`meta[name="${name}"]`)?.content;
	const glue = meta('wasm-js');
	const binary = meta('wasm-bin');
	if (!glue || !binary) return;

	const load = () =>
		import(glue)
			.then((mod) => mod.default({ module_or_path: binary }))
			.catch((err) => console.error('failed to load the site module', err));

	const idle = () =>
		'requestIdleCallback' in window ? requestIdleCallback(load, { timeout: 2000 }) : setTimeout(load, 200);

	if (document.readyState === 'complete') idle();
	else addEventListener('load', idle, { once: true });
})();
