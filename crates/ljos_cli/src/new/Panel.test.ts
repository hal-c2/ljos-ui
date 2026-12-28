import { test, expect } from "ljos:test";

test.use({ app: "./Main.ljos" });

test("a click counts", async (app) => {
    await expect(app.find("#count")).toHaveText("Clicks: 0");
    await app.click('role=button[name="Click"]');
    await expect(app.find("#count")).toHaveText("Clicks: 1");
});
