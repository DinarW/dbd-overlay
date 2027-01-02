// Reads the longest streak with each killer on the page of DBD streaks, as a visitor
// would see it. Changes nothing there. Says nothing while the page is still loading.
(() => {
  const killers = {};
  for (const row of document.querySelectorAll('[data-board="hatch"] [role="button"]')) {
    const picture = row.querySelector('img[src*="/portraits/"]')?.getAttribute("src") ?? "";
    const killer = /([\w-]+)\.\w+(\?|$)/.exec(picture)?.[1];
    // The first number is the place in the list. The other one can be there twice,
    // for narrow and for wide screens.
    const numbers = [...row.querySelectorAll(".streak-count")].map((number) => number.textContent.trim());
    const wins = numbers.slice(1).find((number) => /^\d{1,3}([,. ]?\d{3})*$/.test(number));
    if (!killer || !wins || /unverified/i.test(row.textContent)) continue;
    killers[killer] = Math.max(killers[killer] ?? 0, Number(wins.replace(/\D/g, "")));
  }
  return { killers };
})()
