import { test, expect } from "ljos:test";

test.use({ app: "./Main.ljos" });

test("a click counts", async (app) => {
    await expect(app.find("#count")).toHaveText("Clicked 0 times");
    await app.click('role=button[name="Click"]');
    await expect(app.find("#count")).toHaveText("Clicked 1 time");
});
