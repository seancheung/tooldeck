export function main(ctx, event) {
  if (event?.type === 'open') ctx.clearOutput();
  const greeting = `${ctx.settings.prefix || 'Hello'}, ToolDeck!`;
  ctx.log(ctx.settings.uppercase ? greeting.toUpperCase() : greeting);
}
