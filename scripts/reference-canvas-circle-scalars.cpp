// Isolated scalar adapter, NOT a linked/instrumented Blink/Skia renderer.
// Operation order/dispatch derived from pinned primary source in
// rust/third_party/skia/circle-sources.json. No AA or generic arc implementation.
// Copyright 2019, 2025 Google LLC; Copyright 2006 The Android Open Source Project.
// RadToDeg: Copyright 2024 The Chromium Authors (chromium/LICENSE).
// Blink dispatch copyright Apple et al.: chromium/canvas-path-LICENSE.
// Skia BSD: rust/third_party/skia/LICENSE.
#include <array>
#include <bit>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <iostream>
#include <numbers>
#include <string>

using Point = std::array<float, 2>;
template <class A> void bits(const A& values) {
    std::cout << '[';
    bool first = true;
    for (float v : values) {
        if (!first) std::cout << ',';
        first = false;
        std::cout << std::bit_cast<uint32_t>(v);
    }
    std::cout << ']';
}
int main() {
    std::string sx, sy, sr;
    int enabled;
    while (std::cin >> sx >> sy >> sr >> enabled) {
        double dx=std::strtod(sx.c_str(),nullptr), dy=std::strtod(sy.c_str(),nullptr), dr=std::strtod(sr.c_str(),nullptr);
        if (!std::isfinite(dx) || !std::isfinite(dy) || !std::isfinite(dr) ||
            std::abs(dx)>8192 || std::abs(dy)>8192 || std::abs(dr)>8192) return 2;
        float x=static_cast<float>(dx), y=static_cast<float>(dy), r=static_cast<float>(dr);
        int route = r<0 ? 0 : r==0 ? 1 : enabled && r>=1 ? 3 : 2;
        std::array<float,4> rect{}, weights{};
        std::array<float,2> degrees{};
        std::array<Point,9> points{};
        if (route>=2) {
            rect={x-r,y-r,x+r,y+r};
            float end=static_cast<float>(std::numbers::pi_v<double>*2);
            degrees={0,end*(180/std::numbers::pi_v<float>)};
            if (route==3) {
                float l=rect[0], t=rect[1], right=rect[2], b=rect[3];
                float cx=static_cast<float>(0.5*(static_cast<double>(l)+right));
                float cy=static_cast<float>(0.5*(static_cast<double>(t)+b));
                std::array<Point,4> oval={Point{cx,t},Point{right,cy},Point{cx,b},Point{l,cy}};
                std::array<Point,4> corners={Point{l,t},Point{right,t},Point{right,b},Point{l,b}};
                unsigned index=1;
                points[0]=oval[index];
                for (unsigned i=0;i<4;++i) {
                    index=(index+1)%4;
                    points[i*2+1]=corners[index];
                    points[i*2+2]=oval[index];
                }
                weights.fill(0.707106781f);
            }
        }
        std::cout << "{\"cast\":"; bits(std::array{x,y,r});
        std::cout << ",\"route\":" << route << ",\"oval\":"; bits(rect);
        std::cout << ",\"degrees\":"; bits(degrees);
        std::cout << ",\"points\":[";
        for (unsigned i=0;i<9;++i) {if(i)std::cout<<',';bits(points[i]);}
        std::cout << "],\"weights\":"; bits(weights); std::cout << "}\n";
    }
}
