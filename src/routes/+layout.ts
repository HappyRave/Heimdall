export const ssr = false;
// The site's demo is prerendered instead, so its page links the scripts relatively and runs from any folder.
export const prerender = import.meta.env.MODE === "demo";
