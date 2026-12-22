self.onmessage = async ({ data: { method, args, id } }) => {
  try {
    if (method === "init") {
      await wasm_bindgen({ module_or_path: args[0] });
      postMessage({ id, result: true });
      return;
    }
    const result = wasm_bindgen[method](...args);
    postMessage({ id, result });
  } catch (ex) {
    postMessage({ id, error: ex?.msg ? ex : { msg: String(ex) } });
  }
};
