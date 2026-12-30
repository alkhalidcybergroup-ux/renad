/* Renad v0.7.0 C FFI helper example */
#include <math.h>

double renad_c_kinetic_energy(double mass, double speed) {
    return 0.5 * mass * speed * speed;
}

int renad_c_add_int(int a, int b) {
    return a + b;
}

double renad_c_gravity_drop(double y0, double t) {
    double g = 9.81;
    double y = y0 - 0.5 * g * t * t;
    return y > 0.0 ? y : 0.0;
}
