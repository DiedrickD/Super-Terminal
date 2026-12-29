# ZXing keeps its results in EnumMap, which finds the values of an enum by name.
# Without this the app stops the moment a QR code is read.
-keepclassmembers enum * {
    public static **[] values();
    public static ** valueOf(java.lang.String);
}
# Kept by name, so the finished APK can be checked with a real QR code.
-keep class app.superterminal.mobile.Qr {
    static java.lang.String read(byte[], int, int, int);
}
