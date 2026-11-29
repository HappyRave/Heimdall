// A Notepad window's side list: one link per h3 of the document, following the scroll.
export function notepadToc(doc, toc, pos) {
  const heads = [...doc.querySelectorAll('h3')];
  toc.innerHTML = heads.map((h) => `<a href="#${h.id}">${h.dataset.toc ?? h.textContent}</a>`).join('');
  const links = [...toc.querySelectorAll('a')];
  toc.addEventListener('click', (e) => {
    const a = e.target.closest('a');
    if (!a) return;
    e.preventDefault();
    doc.scrollTo({ top: document.getElementById(a.hash.slice(1)).offsetTop - doc.offsetTop - 12 });
  });
  function spy() {
    const y = doc.scrollTop + 40;
    let at = 0;
    heads.forEach((h, i) => h.offsetTop - doc.offsetTop <= y && (at = i));
    // A last section too short to reach the top still gets its link once the end is in view.
    if (doc.scrollTop + doc.clientHeight >= doc.scrollHeight - 2) {
      at = heads.length - 1;
    }
    links.forEach((a, i) => a.classList.toggle('on', i === at));
    pos.textContent = `Ln ${Math.round(doc.scrollTop / 26) + 1}, Col 1`;
  }
  doc.addEventListener('scroll', spy, { passive: true });
  spy();
}
