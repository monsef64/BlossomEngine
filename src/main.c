#include "raylib.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(int argc, char **argv)
{
    const int smoke_test = argc == 2 && strcmp(argv[1], "--smoke-test") == 0;
    const Camera3D camera = {
        .position = { 52.0f, 55.0f, 52.0f },
        .target = { 0.0f, 0.0f, 0.0f },
        .up = { 0.0f, 1.0f, 0.0f },
        .fovy = 45.0f,
        .projection = CAMERA_PERSPECTIVE
    };

    if (getenv("DISPLAY") == NULL || getenv("DISPLAY")[0] == '\0') {
        fputs("An X11 display is required to run BlossomEngine.\n", stderr);
        return 1;
    }

    SetConfigFlags(FLAG_WINDOW_RESIZABLE | FLAG_MSAA_4X_HINT);
    InitWindow(1280, 720, "BlossomEngine");
    if (!IsWindowReady()) return 1;
    SetTargetFPS(60);

    do {
        BeginDrawing();
        ClearBackground(RAYWHITE);

        BeginMode3D(camera);
        DrawGrid(64, 1.0f);
        DrawCube((Vector3){ 0.0f, 1.0f, 0.0f }, 2.0f, 2.0f, 2.0f, BLUE);
        DrawCubeWires((Vector3){ 0.0f, 1.0f, 0.0f }, 2.0f, 2.0f, 2.0f, DARKBLUE);
        EndMode3D();

        DrawText("64 x 64 grid", 20, 20, 20, DARKGRAY);
        EndDrawing();
    } while (!smoke_test && !WindowShouldClose());

    CloseWindow();
    return 0;
}
